//! Expectations come from `dlls/windows.ui.core.textinput/{main.c,services.c,vector.c}` and
//! `tests/textinput.c`. Refcount assertions in that test file are COM plumbing and are skipped.

use std::rc::Rc;

use super::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

const GUID_OTHER: Guid = Guid {
    data1: 1,
    data2: 2,
    data3: 3,
    data4: [4; 8],
};

fn vec_of(values: &[i32]) -> (Vector<i32>, Vec<Rc<i32>>) {
    let rcs: Vec<Rc<i32>> = values.iter().map(|v| Rc::new(*v)).collect();
    let mut v = Vector::new(OCCLUSION_IIDS);
    for rc in &rcs {
        assert_eq!(v.append(Rc::clone(rc)), S_OK);
    }
    (v, rcs)
}

#[test]
fn contract_constants() {
    assert_eq!(MODULE, "windows.ui.core.textinput.dll");
    assert_eq!(IMPORTS, "combase");
    assert_eq!(
        (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
        (3, 0, 5)
    );
}

#[test]
fn hresult_helpers() {
    assert!(succeeded(S_OK) && succeeded(S_FALSE));
    assert!(failed(E_NOTIMPL) && failed(E_BOUNDS) && !failed(S_OK));
    assert_eq!(E_BOUNDS as u32, 0x8000_000B);
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE as u32, 0x8004_0111);
}

#[test]
fn dll_exports() {
    // main.c DllGetClassObject; libs/winecrt0/dll_canunload.c DllCanUnloadNow.
    assert_eq!(dll_get_class_object(), CLASS_E_CLASSNOTAVAILABLE);
    assert_eq!(dll_can_unload_now(), S_FALSE);
}

#[test]
fn activation_factory_dispatch() {
    assert_eq!(
        dll_get_activation_factory(&wide(CORE_INPUT_VIEW_CLASS)),
        Ok(ActivationFactory::CoreInputView(CoreInputViewStatics))
    );
    assert_eq!(
        dll_get_activation_factory(&wide(CORE_TEXT_SERVICES_MANAGER_CLASS)),
        Ok(ActivationFactory::CoreTextServicesManager(
            CoreTextServicesManagerStatics
        ))
    );
    // wcscmp stops at the first NUL.
    let mut nul = wide(CORE_INPUT_VIEW_CLASS);
    nul.extend([0, 0x41]);
    assert!(dll_get_activation_factory(&nul).is_ok());
    let mut nul = wide(CORE_TEXT_SERVICES_MANAGER_CLASS);
    nul.push(0);
    assert!(dll_get_activation_factory(&nul).is_ok());
    for bad in [
        "",
        "Windows.UI.ViewManagement.Core.CoreInputViewX",
        "windows.ui.text.core.coretextservicesmanager",
    ] {
        assert_eq!(
            dll_get_activation_factory(&wide(bad)),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
    }
}

#[test]
fn core_input_view_statics_interfaces() {
    // tests/textinput.c test_CoreInputViewStatics: IAgileObject is unsupported.
    let f = CoreInputViewStatics;
    for iid in [IID_IUNKNOWN, IID_IINSPECTABLE, IID_IACTIVATIONFACTORY] {
        assert_eq!(f.query_interface(&iid), Ok(Interface::ActivationFactory));
    }
    assert_eq!(
        f.query_interface(&IID_ICOREINPUTVIEWSTATICS),
        Ok(Interface::CoreInputViewStatics)
    );
    assert_eq!(f.query_interface(&IID_IAGILEOBJECT), Err(E_NOINTERFACE));
    assert_eq!(f.query_interface(&GUID_OTHER), Err(E_NOINTERFACE));
    assert_eq!(f.activate_instance(), E_NOTIMPL);
    assert_eq!(f.get_iids(), E_NOTIMPL);
    assert_eq!(f.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(f.get_trust_level(), Err(E_NOTIMPL));
}

#[test]
fn core_input_view_interfaces_and_methods() {
    // tests/textinput.c test_CoreInputView.
    let view = CoreInputViewStatics.get_for_current_view();
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_ICOREINPUTVIEW,
    ] {
        assert_eq!(view.query_interface(&iid), Ok(Interface::CoreInputView));
    }
    assert_eq!(
        view.query_interface(&IID_ICOREINPUTVIEW2),
        Ok(Interface::CoreInputView2)
    );
    assert_eq!(
        view.query_interface(&IID_ICOREINPUTVIEW3),
        Ok(Interface::CoreInputView3)
    );
    assert_eq!(
        view.query_interface(&IID_ICOREINPUTVIEW4),
        Ok(Interface::CoreInputView4)
    );
    assert_eq!(
        view.query_interface(&IID_IWEAKREFERENCESOURCE),
        Ok(Interface::WeakReferenceSource)
    );
    assert_eq!(
        view.query_interface(&IID_IWEAKREFERENCE),
        Err(E_NOINTERFACE)
    );
    assert_eq!(view.get_iids(), E_NOTIMPL);
    assert_eq!(view.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(view.get_trust_level(), Err(E_NOTIMPL));

    let occlusions = view.get_core_input_view_occlusions();
    assert_eq!(occlusions.size(), 0);
    assert_eq!(occlusions.get_at(0).err(), Some(E_BOUNDS));

    let tok = EventRegistrationToken { value: 0xdead_beef };
    assert_eq!(view.add_occlusions_changed(), Ok(tok));
    assert_eq!(view.remove_occlusions_changed(tok), E_NOTIMPL);
    assert_eq!(view.try_show_primary_view(), Ok(true));
    assert_eq!(view.try_hide_primary_view(), Ok(true));
    assert_eq!(
        view.add_xy_focus_transferring_from_primary_view(),
        Err(E_NOTIMPL)
    );
    assert_eq!(
        view.remove_xy_focus_transferring_from_primary_view(tok),
        E_NOTIMPL
    );
    assert_eq!(
        view.add_xy_focus_transferred_to_primary_view(),
        Err(E_NOTIMPL)
    );
    assert_eq!(
        view.remove_xy_focus_transferred_to_primary_view(tok),
        E_NOTIMPL
    );
    assert_eq!(
        view.try_transfer_xy_focus_to_primary_view(Rect::default(), 3),
        Err(E_NOTIMPL)
    );
    assert_eq!(view.try_show(), Err(E_NOTIMPL));
    assert_eq!(
        view.try_show_with_kind(CoreInputViewKind::Symbols as i32),
        Err(E_NOTIMPL)
    );
    assert_eq!(view.try_hide(), Err(E_NOTIMPL));
    assert_eq!(view.add_primary_view_showing(), Err(E_NOTIMPL));
    assert_eq!(view.remove_primary_view_showing(tok), E_NOTIMPL);
    assert_eq!(view.add_primary_view_hiding(), Ok(DUMMY_EVENT_TOKEN));
    assert_eq!(view.remove_primary_view_hiding(tok), E_NOTIMPL);
    assert_eq!(view.query_interface(&GUID_OTHER), Err(E_NOINTERFACE));
}

#[test]
fn text_services_manager() {
    // tests/textinput.c test_CoreTextServicesManager: statics is not on the manager.
    let f = CoreTextServicesManagerStatics;
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IACTIVATIONFACTORY,
    ] {
        assert_eq!(f.query_interface(&iid), Ok(Interface::ActivationFactory));
    }
    assert_eq!(
        f.query_interface(&IID_ICORETEXTSERVICESMANAGERSTATICS),
        Ok(Interface::CoreTextServicesManagerStatics)
    );
    assert_eq!(f.query_interface(&GUID_OTHER), Err(E_NOINTERFACE));
    // services.c factory_ActivateInstance returns S_OK; the other stubs return E_NOTIMPL.
    assert_eq!(f.activate_instance(), S_OK);
    assert_eq!(f.get_iids(), E_NOTIMPL);
    assert_eq!(f.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(f.get_trust_level(), Err(E_NOTIMPL));

    let m = f.get_for_current_view();
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_ICORETEXTSERVICESMANAGER,
    ] {
        assert_eq!(
            m.query_interface(&iid),
            Ok(Interface::CoreTextServicesManager)
        );
    }
    assert_eq!(
        m.query_interface(&IID_ICORETEXTSERVICESMANAGERSTATICS),
        Err(E_NOINTERFACE)
    );
    assert_eq!(m.get_trust_level(), Ok(TrustLevel::FullTrust));
    assert_eq!(TrustLevel::FullTrust as i32, 2);
    assert_eq!(
        (
            TrustLevel::BaseTrust as i32,
            TrustLevel::PartialTrust as i32
        ),
        (0, 1)
    );
    assert_eq!(m.get_iids(), E_NOTIMPL);
    assert_eq!(m.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(m.get_input_language(), E_NOTIMPL);
    assert_eq!(m.add_input_language_changed(), Err(E_NOTIMPL));
    assert_eq!(
        m.remove_input_language_changed(DUMMY_EVENT_TOKEN),
        E_NOTIMPL
    );
    assert_eq!(m.create_edit_context(), E_NOTIMPL);
}

#[test]
fn enum_and_value_types() {
    assert_eq!(CoreInputViewKind::Emoji as i32, 3);
    assert_eq!(
        CoreInputViewKind::Default as i32 + CoreInputViewKind::Keyboard as i32,
        1
    );
    assert_eq!(CoreInputViewKind::Handwriting as i32, 2);
    assert_eq!(CoreInputViewOcclusionKind::Overlay as i32, 2);
    assert_eq!(
        CoreInputViewOcclusionKind::Docked as i32 + CoreInputViewOcclusionKind::Floating as i32,
        1
    );
    assert_eq!(CoreInputViewXYFocusTransferDirection::Left as i32, 3);
    assert_eq!(
        (
            CoreInputViewXYFocusTransferDirection::Up as i32,
            CoreInputViewXYFocusTransferDirection::Right as i32,
            CoreInputViewXYFocusTransferDirection::Down as i32
        ),
        (0, 1, 2)
    );
    let occ = CoreInputViewOcclusion {
        occluding_rect: Rect::default(),
        occlusion_kind: CoreInputViewOcclusionKind::Docked,
    };
    assert_eq!(
        occ.occluding_rect,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0
        }
    );
    assert_eq!(IID_ICOREINPUTVIEWOCCLUSION.data1, 0xCC36_CE06);
}

#[test]
fn vector_interfaces() {
    let (v, _) = vec_of(&[]);
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IVECTOR_COREINPUTVIEWOCCLUSION,
    ] {
        assert_eq!(v.query_interface(&iid), Ok(Interface::Vector));
    }
    assert_eq!(
        v.query_interface(&IID_IITERABLE_COREINPUTVIEWOCCLUSION),
        Ok(Interface::Iterable)
    );
    assert_eq!(
        v.query_interface(&IID_IVECTORVIEW_COREINPUTVIEWOCCLUSION),
        Err(E_NOINTERFACE)
    );
    assert_eq!(v.get_iids(), E_NOTIMPL);
    assert_eq!(v.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(v.get_trust_level(), Err(E_NOTIMPL));

    let view = v.get_view();
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IVECTORVIEW_COREINPUTVIEWOCCLUSION,
    ] {
        assert_eq!(view.query_interface(&iid), Ok(Interface::VectorView));
    }
    assert_eq!(
        view.query_interface(&IID_IITERABLE_COREINPUTVIEWOCCLUSION),
        Ok(Interface::Iterable)
    );
    assert_eq!(
        view.query_interface(&IID_IVECTOR_COREINPUTVIEWOCCLUSION),
        Err(E_NOINTERFACE)
    );

    let it = view.first();
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IITERATOR_COREINPUTVIEWOCCLUSION,
    ] {
        assert_eq!(it.query_interface(&iid), Ok(Interface::Iterator));
    }
    assert_eq!(
        it.query_interface(&IID_IITERABLE_COREINPUTVIEWOCCLUSION),
        Err(E_NOINTERFACE)
    );
    assert_eq!(it.query_interface(&GUID_OTHER), Err(E_NOINTERFACE));
    assert_eq!(view.query_interface(&GUID_OTHER), Err(E_NOINTERFACE));
    assert_eq!(v.query_interface(&GUID_OTHER), Err(E_NOINTERFACE));
}

#[test]
fn vector_basic_operations() {
    let (mut v, rcs) = vec_of(&[10, 20, 30]);
    assert_eq!(v.size(), 3);
    assert_eq!(*v.get_at(1).unwrap(), 20);
    assert_eq!(v.get_at(3).err(), Some(E_BOUNDS));
    assert_eq!(v.index_of(&rcs[2]), (2, true));
    // Identity, not value equality.
    assert_eq!(v.index_of(&Rc::new(10)), (0, false));

    let extra = Rc::new(99);
    assert_eq!(v.set_at(0, Rc::clone(&extra)), S_OK);
    assert_eq!(v.index_of(&extra), (0, true));
    assert_eq!(v.set_at(3, Rc::clone(&extra)), E_BOUNDS);

    assert_eq!(v.insert_at(1, Rc::new(5)), S_OK);
    assert_eq!(v.insert_at(v.size(), Rc::new(6)), S_OK);
    assert_eq!(v.insert_at(v.size() + 1, Rc::new(7)), E_BOUNDS);
    let all: Vec<i32> = v.get_many(0, 10).unwrap().iter().map(|r| **r).collect();
    assert_eq!(all, [99, 5, 20, 30, 6]);

    assert_eq!(v.remove_at(1), S_OK);
    assert_eq!(v.remove_at(4), E_BOUNDS);
    assert_eq!(v.remove_at_end(), S_OK);
    assert_eq!(v.size(), 3);
    assert_eq!(v.clear(), S_OK);
    assert_eq!(v.size(), 0);
    assert_eq!(v.remove_at_end(), S_OK);
    assert_eq!(v.remove_at(0), E_BOUNDS);
}

#[test]
fn vector_get_many_and_replace_all() {
    let (mut v, rcs) = vec_of(&[1, 2, 3, 4]);
    assert_eq!(v.get_many(1, 2).unwrap().len(), 2);
    assert_eq!(v.get_many(2, 100).unwrap().len(), 2);
    assert_eq!(v.get_many(0, 0).unwrap().len(), 0);
    assert_eq!(v.get_many(4, 1).err(), Some(E_BOUNDS));
    assert_eq!(v.get_many(4, 0).err(), Some(E_BOUNDS));

    assert_eq!(v.replace_all(&rcs[2..]), S_OK);
    assert_eq!(v.size(), 2);
    assert_eq!(*v.get_at(0).unwrap(), 3);
    assert_eq!(v.replace_all(&[]), S_OK);
    assert_eq!(v.size(), 0);
}

#[test]
fn view_is_a_snapshot() {
    let (mut v, rcs) = vec_of(&[1, 2, 3]);
    let view = v.get_view();
    assert_eq!(v.clear(), S_OK);
    assert_eq!(v.size(), 0);
    assert_eq!(view.size(), 3);
    assert_eq!(*view.get_at(2).unwrap(), 3);
    assert_eq!(view.get_at(3).err(), Some(E_BOUNDS));
    assert_eq!(view.index_of(&rcs[1]), (1, true));
    assert_eq!(view.index_of(&Rc::new(2)), (0, false));
    assert_eq!(view.get_many(1, 5).unwrap().len(), 2);
    assert_eq!(view.get_many(3, 5).err(), Some(E_BOUNDS));
}

#[test]
fn iterator_state_machine() {
    let (v, _) = vec_of(&[7, 8]);
    let mut it = v.first();
    assert!(it.has_current());
    assert_eq!(*it.current().unwrap(), 7);
    // iterator_GetMany does not advance.
    assert_eq!(it.get_many(5).unwrap().len(), 2);
    assert_eq!(it.get_many(5).unwrap().len(), 2);
    assert!(it.move_next());
    assert_eq!(*it.current().unwrap(), 8);
    assert_eq!(it.get_many(1).unwrap().len(), 1);
    assert!(!it.move_next());
    assert!(!it.has_current());
    assert_eq!(it.current().err(), Some(E_BOUNDS));
    assert_eq!(it.get_many(1).err(), Some(E_BOUNDS));
    // Exhausted: stays put.
    assert!(!it.move_next());
    assert!(!it.has_current());

    let (empty, _) = vec_of(&[]);
    let it = empty.first();
    assert!(!it.has_current());
    assert_eq!(it.current().err(), Some(E_BOUNDS));
}

#[test]
fn widl_collection_iids_are_distinct() {
    let ids = [
        OCCLUSION_IIDS.vector,
        OCCLUSION_IIDS.view,
        OCCLUSION_IIDS.iterable,
        OCCLUSION_IIDS.iterator,
    ];
    for (i, a) in ids.iter().enumerate() {
        for b in &ids[i + 1..] {
            assert_ne!(a, b);
        }
    }
}
