use mpf_win32u::is_valid_gamma_ramps;

fn linear_ramps() -> [[u16; 256]; 3] {
    let mut ramps = [[0; 256]; 3];
    for ramp in &mut ramps {
        for (index, value) in ramp.iter_mut().enumerate() {
            *value = (index * 257) as u16;
        }
    }
    ramps
}

#[test]
fn accepts_steep_linear_ramps_from_wine_gamma_test() {
    assert!(is_valid_gamma_ramps(&linear_ramps()));
}

#[test]
fn rejects_flat_and_overly_bright_ramps_from_wine_gamma_test() {
    for channel in 0..3 {
        let mut ramps = linear_ramps();
        ramps[channel] = [0; 256];
        assert!(!is_valid_gamma_ramps(&ramps), "flat channel {channel}");

        let mut ramps = linear_ramps();
        ramps[channel][1] = 0x7fff;
        ramps[channel][2..].fill(0xffff);
        assert!(!is_valid_gamma_ramps(&ramps), "bright channel {channel}");
    }
}

#[test]
fn accepts_a_ramp_with_an_interior_sample_at_the_first_endpoint() {
    let mut ramps = linear_ramps();
    ramps[1][1] = ramps[1][0];

    assert!(
        is_valid_gamma_ramps(&ramps),
        "a repeated first endpoint should be accepted when other interior samples contribute"
    );
}

#[test]
fn rejects_a_ramp_with_no_interior_samples_above_the_first_endpoint() {
    let mut ramps = linear_ramps();
    let first = ramps[1][0];
    ramps[1][1..255].fill(first);

    assert!(
        !is_valid_gamma_ramps(&ramps),
        "a ramp with increasing endpoints but no contributing interior samples should be rejected"
    );
}

#[test]
fn rejects_entries_outside_the_channel_endpoints() {
    let mut ramps = linear_ramps();
    ramps[1][128] = 60_001;
    ramps[1][255] = 60_000;

    assert!(!is_valid_gamma_ramps(&ramps));
}
