//! The typed `DeploymentError` and the `HRESULT` each variant maps to at the DLL boundary.

use std::collections::HashSet;
use std::error::Error;

use mpf_appxdeploymentclient::{
    find_packages_by_name_publisher, ActivationFactory, DeploymentError, Iid,
    CLASS_E_CLASSNOTAVAILABLE, E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, E_OUTOFMEMORY,
};

const ALL: [DeploymentError; 5] = [
    DeploymentError::ClassNotAvailable,
    DeploymentError::NoInterface,
    DeploymentError::OutOfMemory,
    DeploymentError::InvalidArgument,
    DeploymentError::NotImplemented,
];

#[test]
fn each_variant_maps_to_its_winerror_hresult() {
    let rows = [
        (
            DeploymentError::ClassNotAvailable,
            CLASS_E_CLASSNOTAVAILABLE,
        ),
        (DeploymentError::NoInterface, E_NOINTERFACE),
        (DeploymentError::OutOfMemory, E_OUTOFMEMORY),
        (DeploymentError::InvalidArgument, E_INVALIDARG),
        (DeploymentError::NotImplemented, E_NOTIMPL),
    ];
    for (error, hr) in rows {
        assert_eq!(error.hresult(), hr, "{error:?}");
    }
}

#[test]
fn every_variant_is_a_std_error_with_its_own_message() {
    fn assert_error<E: Error + Send + Sync + 'static>() {}
    assert_error::<DeploymentError>();

    let messages: HashSet<String> = ALL.iter().map(ToString::to_string).collect();
    assert_eq!(messages.len(), ALL.len());
    assert!(messages.iter().all(|message| !message.is_empty()));
}

#[test]
fn methods_return_the_typed_failure() {
    let factory = ActivationFactory::default();
    assert_eq!(
        factory.query_interface(Iid::PackageManager),
        Err(DeploymentError::NoInterface)
    );
    assert_eq!(
        factory.activate_instance(false).err(),
        Some(DeploymentError::OutOfMemory)
    );

    let manager = factory
        .activate_instance(true)
        .expect("allocation succeeds");
    assert_eq!(
        manager.query_interface(Iid::ActivationFactory),
        Err(DeploymentError::NoInterface)
    );
}

#[test]
fn find_packages_reports_its_null_check_as_invalid_argument() {
    assert_eq!(
        find_packages_by_name_publisher(None, None),
        DeploymentError::InvalidArgument.hresult()
    );
    assert_eq!(
        find_packages_by_name_publisher(Some(&[]), Some(&[])),
        DeploymentError::NotImplemented.hresult()
    );
}
