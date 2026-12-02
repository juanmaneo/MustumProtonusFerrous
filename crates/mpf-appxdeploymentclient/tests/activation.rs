use mpf_appxdeploymentclient::{
    dll_get_activation_factory, ActivationFactory, DeploymentError, Iid, PACKAGE_MANAGER_CLASS,
    S_OK,
};

#[test]
fn activation_factory_only_returns_a_factory_for_the_package_manager_class() {
    let class_id: Vec<u16> = PACKAGE_MANAGER_CLASS.encode_utf16().collect();
    let mut factory = ActivationFactory::default();

    assert_eq!(
        dll_get_activation_factory(&mut factory, Some(&class_id)),
        S_OK,
        "matching class ID should return the activation factory"
    );
    assert_eq!(
        factory.ref_count(),
        2,
        "returning the factory should AddRef"
    );

    let other_class_id: Vec<u16> = "Windows.Management.Deployment.Other"
        .encode_utf16()
        .collect();
    assert_ne!(
        dll_get_activation_factory(&mut factory, Some(&other_class_id)),
        S_OK,
        "non-matching class ID should not return the activation factory"
    );
    assert_eq!(
        factory.ref_count(),
        2,
        "a rejected class ID should not change the factory refcount"
    );
}

#[test]
fn activation_instance_returns_a_new_manager_or_out_of_memory() {
    let factory = ActivationFactory::default();

    let manager = factory
        .activate_instance(true)
        .expect("successful allocation should create a package manager");
    assert_eq!(
        manager.ref_count(),
        1,
        "new package manager starts at refcount one"
    );

    assert_eq!(
        factory.activate_instance(false).err(),
        Some(DeploymentError::OutOfMemory),
        "failed allocation should return E_OUTOFMEMORY"
    );
    assert_eq!(
        factory.ref_count(),
        1,
        "activation should not change factory refcount"
    );
}

#[test]
fn factory_query_interface_accepts_activation_factory_and_rejects_package_manager() {
    let factory = ActivationFactory::default();

    assert_eq!(
        factory.query_interface(Iid::ActivationFactory),
        Ok(()),
        "IActivationFactory should be supported"
    );
    assert_eq!(
        factory.query_interface(Iid::PackageManager),
        Err(DeploymentError::NoInterface),
        "IPackageManager should not be supported by the static factory"
    );
    assert_eq!(
        factory.ref_count(),
        2,
        "only a successful query should AddRef"
    );
}
