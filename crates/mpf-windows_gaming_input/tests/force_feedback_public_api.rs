use mpf_windows_gaming_input::force_feedback::{
    ConditionKind, Parameters, PeriodicKind, Timed, Vector3,
};

#[test]
fn parameters_type_ids_follow_wine_numbering() {
    let direction = Vector3::default();
    let timed = Timed::simple(10);
    let condition = Parameters::Condition {
        kind: ConditionKind::Damper,
        direction,
        positive_coeff: 0.0,
        negative_coeff: 0.0,
        max_positive_magnitude: 0.0,
        max_negative_magnitude: 0.0,
        deadzone: 0.0,
        bias: 0.0,
    };
    let periodic = Parameters::Periodic {
        kind: PeriodicKind::SineWave,
        direction,
        timed,
        frequency: 1.0,
        phase: 0.0,
        bias: 0.0,
    };
    let ramp = Parameters::Ramp {
        start: direction,
        end: direction,
        timed,
    };
    let constant = Parameters::Constant { direction, timed };
    assert_eq!(
        [
            constant.type_id(),
            ramp.type_id(),
            periodic.type_id(),
            condition.type_id()
        ],
        [1, 2, 11, 21],
        "type ids must follow Wine numbering"
    );
}
