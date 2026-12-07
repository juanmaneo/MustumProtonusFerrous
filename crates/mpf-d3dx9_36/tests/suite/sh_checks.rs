use mpf_d3dx9_36::{
    sh_add, sh_dot, sh_eval_cone_light, sh_eval_direction, sh_eval_directional_light,
    sh_eval_hemisphere_light, sh_eval_spherical_light, sh_multiply2, sh_multiply3, sh_multiply4,
    sh_rotate, sh_rotate_z, sh_scale, Color, Matrix, Vec3,
};

const PI: f32 = core::f32::consts::PI;

fn dir() -> Vec3 {
    Vec3 {
        x: 0.2,
        y: -0.3,
        z: 0.9,
    }
}

fn channels() -> ([f32; 49], [f32; 49], [f32; 49]) {
    ([0.0; 49], [0.0; 49], [0.0; 49])
}

fn outs<'a>(
    r: &'a mut [f32; 49],
    g: &'a mut [f32; 49],
    b: &'a mut [f32; 49],
) -> [&'a mut [f32]; 3] {
    [r, g, b]
}

#[test]
fn add_dot_scale_and_multiply2_match_exact_arithmetic() {
    let a = [0.25, -0.5, 0.75, 1.0];
    let b = [0.5, 0.25, -0.25, 0.5];
    let mut out = [0.0; 4];
    sh_add(&mut out, 2, &a, &b);
    assert_eq!(out, [0.75, -0.25, 0.5, 1.5]);
    assert_eq!(
        sh_dot(2, &a, &b).to_bits(),
        (a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]).to_bits()
    );
    sh_scale(&mut out, 2, &a, -2.0);
    assert_eq!(out, [-0.5, 1.0, -1.5, -2.0]);
    sh_multiply2(&mut out, &a, &b);
    assert_eq!(
        out[0].to_bits(),
        (0.28209479f32 * (a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3])).to_bits()
    );
    assert_eq!(
        out[1].to_bits(),
        (0.28209479f32 * a[0] * b[1] + 0.28209479f32 * b[0] * a[1]).to_bits()
    );
}

#[test]
fn direction_orders_preserve_unwritten_coefficients_and_match_reference_terms() {
    let direction = dir();
    let mut out = [41.0; 49];
    sh_eval_direction(&mut out, 1, direction);
    assert_eq!(out, [41.0; 49]);
    sh_eval_direction(&mut out, 7, direction);
    assert_eq!(out, [41.0; 49]);

    let pi = core::f32::consts::PI;
    for order in 2..=6 {
        out.fill(41.0);
        sh_eval_direction(&mut out, order, direction);
        let dirzz = direction.z * direction.z;
        assert_eq!(out[0].to_bits(), (0.5f32 / pi.sqrt()).to_bits());
        assert_eq!(
            out[3].to_bits(),
            (-0.5f32 / (pi / 3.0).sqrt() * direction.x).to_bits()
        );
        if order >= 3 {
            assert_eq!(
                out[6].to_bits(),
                (0.25f32 / (pi / 5.0).sqrt() * (3.0 * dirzz - 1.0)).to_bits()
            );
        }
        if order >= 4 {
            assert_eq!(
                out[12].to_bits(),
                ((7.0 / pi).sqrt() / 4.0 * direction.z * (5.0 * dirzz - 3.0)).to_bits()
            );
        }
        if order >= 5 {
            let dirxx = direction.x * direction.x;
            let diryy = direction.y * direction.y;
            assert_eq!(
                out[20].to_bits(),
                (3.0 / (16.0 * pi.sqrt()) * (35.0 * dirzz * dirzz - 30.0 * dirzz + 3.0)).to_bits()
            );
            assert_eq!(
                out[24].to_bits(),
                (3.0 / 16.0
                    * (35.0 / pi).sqrt()
                    * (dirxx * dirxx - 6.0 * (direction.x * direction.y).powi(2) + diryy * diryy))
                    .to_bits()
            );
        }
        if order >= 6 {
            assert!(out[..36].iter().all(|v| v.is_finite()));
        }
        assert_eq!(
            &out[(order * order) as usize..],
            &[41.0; 49][(order * order) as usize..]
        );
    }
}

#[test]
fn directional_cone_hemisphere_and_spherical_lights_cover_orders_and_edges() {
    let direction = dir();
    for order in 2..=6 {
        let mut expected_scale = 0.75;
        if order > 2 {
            expected_scale += 5.0 / 16.0;
        }
        if order > 4 {
            expected_scale -= 3.0 / 32.0;
        }
        expected_scale /= PI;

        let (mut directional_r, mut directional_g, mut directional_b) = channels();
        sh_eval_directional_light(
            order,
            direction,
            [0.5, 0.25, 0.75],
            outs(&mut directional_r, &mut directional_g, &mut directional_b),
        );
        let y0 = 0.5f32 / PI.sqrt();
        let temp = y0 / expected_scale;
        assert_eq!(directional_r[0].to_bits(), (0.5 * temp).to_bits());
        assert_eq!(directional_g[0].to_bits(), (0.25 * temp).to_bits());
        assert_eq!(directional_b[0].to_bits(), (0.75 * temp).to_bits());

        let (mut cone_r, mut cone_g, mut cone_b) = channels();
        sh_eval_cone_light(
            order,
            direction,
            -0.25,
            [0.5, 0.25, 0.75],
            outs(&mut cone_r, &mut cone_g, &mut cone_b),
        );
        assert_eq!(cone_r, directional_r);
        assert_eq!(cone_g, directional_g);
        assert_eq!(cone_b, directional_b);

        for radius in [0.3, 2.0] {
            let (mut radius_r, mut radius_g, mut radius_b) = channels();
            sh_eval_cone_light(
                order,
                direction,
                radius,
                [0.5, 0.25, 0.75],
                outs(&mut radius_r, &mut radius_g, &mut radius_b),
            );
            let clamped = if radius > PI / 2.0 { PI / 2.0 } else { radius };
            let scale = 2.0 * PI * (1.0 - radius.cos()) / (clamped.sin() * clamped.sin());
            let expected = (0.5f32 / PI.sqrt() * scale) * 0.5;
            assert_eq!(radius_r[0].to_bits(), expected.to_bits());
            assert_eq!(radius_g[0].to_bits(), (expected * 0.5).to_bits());
            assert_eq!(radius_b[0].to_bits(), (expected * 1.5).to_bits());
        }

        let (mut spherical_r, mut spherical_g, mut spherical_b) = channels();
        sh_eval_spherical_light(
            order,
            direction,
            -0.5,
            [0.3, 0.4, 0.5],
            outs(&mut spherical_r, &mut spherical_g, &mut spherical_b),
        );
        let dist =
            (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z)
                .sqrt();
        let angle = (0.5f32 / dist).asin();
        let cap = 2.0 * PI * (1.0 - angle.cos());
        let expected = (0.5f32 / PI.sqrt() * cap) * 0.3;
        assert_eq!(spherical_r[0].to_bits(), expected.to_bits());
        assert_eq!(
            spherical_g[0].to_bits(),
            ((0.5f32 / PI.sqrt() * cap) * 0.4).to_bits()
        );
        assert_eq!(
            spherical_b[0].to_bits(),
            ((0.5f32 / PI.sqrt() * cap) * 0.5).to_bits()
        );
    }

    let top = Color {
        r: 1.0,
        g: 0.5,
        b: 0.2,
        a: 1.0,
    };
    let bottom = Color {
        r: 0.1,
        g: 0.25,
        b: 0.4,
        a: 1.0,
    };
    let (mut hemisphere_r, mut hemisphere_g, mut hemisphere_b) = channels();
    sh_eval_hemisphere_light(
        4,
        direction,
        top,
        bottom,
        outs(&mut hemisphere_r, &mut hemisphere_g, &mut hemisphere_b),
    );
    let y0 = 0.5f32 / PI.sqrt();
    assert_eq!(
        hemisphere_r[0].to_bits(),
        (y0 * ((top.r + bottom.r) * 3.0 * PI)).to_bits()
    );
    assert_eq!(
        hemisphere_g[1].to_bits(),
        ((-0.5f32 / (PI / 3.0).sqrt() * direction.y) * ((top.g - bottom.g) * PI)).to_bits()
    );
    assert_eq!(&hemisphere_r[9..16], &[0.0; 7]);

    let zero = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let (mut zero_spherical_r, mut zero_spherical_g, mut zero_spherical_b) = channels();
    sh_eval_spherical_light(
        3,
        zero,
        0.2,
        [1.0, 0.5, 0.25],
        outs(
            &mut zero_spherical_r,
            &mut zero_spherical_g,
            &mut zero_spherical_b,
        ),
    );
    assert_eq!(
        zero_spherical_r[0].to_bits(),
        ((0.5f32 / PI.sqrt()) * (2.0 * PI) * 1.0).to_bits()
    );
    assert_eq!(
        zero_spherical_g[0].to_bits(),
        ((0.5f32 / PI.sqrt()) * (2.0 * PI) * 0.5).to_bits()
    );
    assert_eq!(
        zero_spherical_b[0].to_bits(),
        ((0.5f32 / PI.sqrt()) * (2.0 * PI) * 0.25).to_bits()
    );
}

#[test]
fn products_rotate_and_scale_cover_valid_orders_and_leave_tails_untouched() {
    let a: [f32; 20] = core::array::from_fn(|i| (i as f32 + 1.0) / 17.0);
    let b: [f32; 20] = core::array::from_fn(|i| (20.0 - i as f32) / 19.0);
    let mut out = [77.0; 20];
    sh_multiply3(&mut out, &a, &b);
    assert_eq!(
        out[0].to_bits(),
        (0.28209479f32 * a[0] * b[0]
            + 0.28209479 * a[1] * b[1]
            + 0.28209480 * a[2] * b[2]
            + 0.28209479 * a[3] * b[3]
            + 0.28209479 * a[4] * b[4]
            + 0.28209479 * a[5] * b[5]
            + 0.28209480 * a[6] * b[6]
            + 0.28209479 * a[7] * b[7]
            + 0.28209479 * a[8] * b[8])
            .to_bits()
    );
    assert!(out[..9].iter().all(|x| x.is_finite()));
    assert_eq!(&out[9..], &[77.0; 11]);

    out.fill(77.0);
    sh_multiply4(&mut out, &a, &b);
    assert!(out[..16].iter().all(|x| x.is_finite()));
    assert_eq!(&out[16..], &[77.0; 4]);

    let mut sparse_a = [0.0; 16];
    let mut sparse_b = [0.0; 16];
    let mut sparse_out = [19.0; 16];
    sparse_a[0] = 1.0;
    sparse_b[1] = 1.0;
    sh_multiply4(&mut sparse_out, &sparse_a, &sparse_b);
    assert_eq!(sparse_out[1].to_bits(), 0.28209479f32.to_bits());

    let source: [f32; 36] = core::array::from_fn(|i| i as f32 + 0.125);
    let mut rotated = [0.0; 36];
    for order in 2..=6 {
        rotated.fill(77.0);
        sh_rotate_z(&mut rotated, order, 0.0, &source);
        assert_eq!(
            &rotated[..(order * order) as usize],
            &source[..(order * order) as usize]
        );
        if order < 6 {
            assert_eq!(
                &rotated[(order * order) as usize..],
                &[77.0; 36][(order * order) as usize..]
            );
        }
    }
    sh_rotate_z(&mut rotated, 1, 0.2, &source);
    assert_eq!(rotated[0], source[0]);
    sh_rotate_z(&mut rotated, 7, 0.0, &source);
    assert_eq!(rotated, source);

    let matrix = Matrix::identity();
    for order in 2..=3 {
        sh_rotate(&mut rotated, order, matrix, &source);
        assert_eq!(
            &rotated[..(order * order) as usize],
            &source[..(order * order) as usize]
        );
    }
    sh_rotate(&mut rotated, 1, matrix, &source);
    assert_eq!(rotated[0], source[0]);
    sh_rotate(&mut rotated, 7, matrix, &source);
    assert_eq!(rotated[0], source[0]);

    let mut nontrivial = Matrix::identity();
    nontrivial.m[0][0] = 0.8;
    nontrivial.m[1][1] = 0.8;
    nontrivial.m[2][2] = 0.6;
    for order in 4..=6 {
        sh_rotate(&mut rotated, order, nontrivial, &source);
        assert_eq!(rotated[0], source[0]);
        assert!(rotated[..(order * order) as usize]
            .iter()
            .all(|x| x.is_finite()));
    }

    let mut singular = Matrix::identity();
    singular.m[2][2] = 1.0;
    sh_rotate(&mut rotated, 4, singular, &source);
    assert_eq!(rotated[0], source[0]);
    assert!(rotated[..16].iter().all(|x| x.is_finite()));

    sh_scale(&mut rotated, 6, &source, -2.0);
    assert_eq!(rotated[0].to_bits(), (source[0] * -2.0).to_bits());
    assert_eq!(rotated[35].to_bits(), (source[35] * -2.0).to_bits());
}

#[test]
fn order_edges_cover_zero_and_clamped_light_evaluations() {
    let values = [0.5, 1.0, -0.25, 2.0];
    let mut out = [17.0; 49];
    sh_add(&mut out, 0, &values, &values);
    assert_eq!(out, [17.0; 49]);
    assert_eq!(
        sh_dot(0, &values, &values).to_bits(),
        (values[0] * values[0]).to_bits()
    );
    sh_scale(&mut out, 0, &values, 3.0);
    assert_eq!(out, [17.0; 49]);

    let direction = dir();
    let (mut rd, mut gd, mut bd) = channels();
    sh_eval_directional_light(
        0,
        direction,
        [1.0, 2.0, 3.0],
        outs(&mut rd, &mut gd, &mut bd),
    );
    assert_eq!((rd, gd, bd), ([0.0; 49], [0.0; 49], [0.0; 49]));

    let (mut rc, mut gc, mut bc) = channels();
    sh_eval_cone_light(
        7,
        direction,
        0.5,
        [1.0, 2.0, 3.0],
        outs(&mut rc, &mut gc, &mut bc),
    );
    assert!(rc[..36].iter().all(|x| x.is_finite()));
    assert!(gc[..36].iter().all(|x| x.is_finite()));
    assert!(bc[..36].iter().all(|x| x.is_finite()));

    let (mut rh, mut gh, mut bh) = channels();
    sh_eval_hemisphere_light(
        7,
        direction,
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        },
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        },
        outs(&mut rh, &mut gh, &mut bh),
    );
    assert_eq!(
        (&rh[..49], &gh[..49], &bh[..49]),
        (&[0.0; 49][..], &[0.0; 49][..], &[0.0; 49][..])
    );

    let (mut rs, mut gs, mut bs) = channels();
    sh_eval_spherical_light(
        7,
        direction,
        0.5,
        [1.0, 2.0, 3.0],
        outs(&mut rs, &mut gs, &mut bs),
    );
    assert!(rs[..36].iter().all(|x| x.is_finite()));
    assert!(gs[..36].iter().all(|x| x.is_finite()));
    assert!(bs[..36].iter().all(|x| x.is_finite()));
}
