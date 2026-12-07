//! Spherical-harmonic routines from Wine's `dlls/d3dx9_36/math.c`.

#![allow(clippy::excessive_precision)]

use crate::{Color, Matrix, Vec3};

const PI: f32 = core::f32::consts::PI;

/// `D3DXSHAdd`.
pub fn sh_add(out: &mut [f32], order: u32, a: &[f32], b: &[f32]) {
    for i in 0..(order * order) as usize {
        out[i] = a[i] + b[i];
    }
}

/// `D3DXSHDot`.
pub fn sh_dot(order: u32, a: &[f32], b: &[f32]) -> f32 {
    let mut sum = a[0] * b[0];
    for i in 1..(order * order) as usize {
        sum += a[i] * b[i];
    }
    sum
}

fn weighted_cap_integral(out: &mut [f32; 6], order: u32, angle: f32) {
    let mut coeff = [0.0; 3];
    coeff[0] = angle.cos();
    out[0] = 2.0 * PI * (1.0 - coeff[0]);
    out[1] = PI * angle.sin() * angle.sin();
    if order <= 2 {
        return;
    }
    out[2] = coeff[0] * out[1];
    if order == 3 {
        return;
    }
    coeff[1] = coeff[0] * coeff[0];
    coeff[2] = coeff[1] * coeff[1];
    out[3] = PI * (-1.25 * coeff[2] + 1.5 * coeff[1] - 0.25);
    if order == 4 {
        return;
    }
    out[4] = -0.25 * PI * coeff[0] * (7.0 * coeff[2] - 10.0 * coeff[1] + 3.0);
    if order == 5 {
        return;
    }
    out[5] = PI * (-2.625 * coeff[2] * coeff[1] + 4.375 * coeff[2] - 1.875 * coeff[1] + 0.125);
}

/// `D3DXSHEvalDirection`. Orders outside `2..=6` leave `out` unchanged.
pub fn sh_eval_direction(out: &mut [f32], order: u32, dir: Vec3) {
    let dirxx = dir.x * dir.x;
    let dirxy = dir.x * dir.y;
    let dirxz = dir.x * dir.z;
    let diryy = dir.y * dir.y;
    let diryz = dir.y * dir.z;
    let dirzz = dir.z * dir.z;
    let dirxxxx = dirxx * dirxx;
    let diryyyy = diryy * diryy;
    let dirzzzz = dirzz * dirzz;
    let dirxyxy = dirxy * dirxy;
    if !(2..=6).contains(&order) {
        return;
    }
    out[0] = 0.5 / PI.sqrt();
    out[1] = -0.5 / (PI / 3.0).sqrt() * dir.y;
    out[2] = 0.5 / (PI / 3.0).sqrt() * dir.z;
    out[3] = -0.5 / (PI / 3.0).sqrt() * dir.x;
    if order == 2 {
        return;
    }
    out[4] = 0.5 / (PI / 15.0).sqrt() * dirxy;
    out[5] = -0.5 / (PI / 15.0).sqrt() * diryz;
    out[6] = 0.25 / (PI / 5.0).sqrt() * (3.0 * dirzz - 1.0);
    out[7] = -0.5 / (PI / 15.0).sqrt() * dirxz;
    out[8] = 0.25 / (PI / 15.0).sqrt() * (dirxx - diryy);
    if order == 3 {
        return;
    }
    out[9] = -(70.0 / PI).sqrt() / 8.0 * dir.y * (3.0 * dirxx - diryy);
    out[10] = (105.0 / PI).sqrt() / 2.0 * dirxy * dir.z;
    out[11] = -(42.0 / PI).sqrt() / 8.0 * dir.y * (-1.0 + 5.0 * dirzz);
    out[12] = (7.0 / PI).sqrt() / 4.0 * dir.z * (5.0 * dirzz - 3.0);
    out[13] = (42.0 / PI).sqrt() / 8.0 * dir.x * (1.0 - 5.0 * dirzz);
    out[14] = (105.0 / PI).sqrt() / 4.0 * dir.z * (dirxx - diryy);
    out[15] = -(70.0 / PI).sqrt() / 8.0 * dir.x * (dirxx - 3.0 * diryy);
    if order == 4 {
        return;
    }
    out[16] = 0.75 * (35.0 / PI).sqrt() * dirxy * (dirxx - diryy);
    out[17] = 3.0 * dir.z * out[9];
    out[18] = 0.75 * (5.0 / PI).sqrt() * dirxy * (7.0 * dirzz - 1.0);
    out[19] = 0.375 * (10.0 / PI).sqrt() * diryz * (3.0 - 7.0 * dirzz);
    out[20] = 3.0 / (16.0 * PI.sqrt()) * (35.0 * dirzzzz - 30.0 * dirzz + 3.0);
    out[21] = 0.375 * (10.0 / PI).sqrt() * dirxz * (3.0 - 7.0 * dirzz);
    out[22] = 0.375 * (5.0 / PI).sqrt() * (dirxx - diryy) * (7.0 * dirzz - 1.0);
    out[23] = 3.0 * dir.z * out[15];
    out[24] = 3.0 / 16.0 * (35.0 / PI).sqrt() * (dirxxxx - 6.0 * dirxyxy + diryyyy);
    if order == 5 {
        return;
    }
    out[25] =
        -3.0 / 32.0 * (154.0 / PI).sqrt() * dir.y * (5.0 * dirxxxx - 10.0 * dirxyxy + diryyyy);
    out[26] = 0.75 * (385.0 / PI).sqrt() * dirxy * dir.z * (dirxx - diryy);
    out[27] = (770.0 / PI).sqrt() / 32.0 * dir.y * (3.0 * dirxx - diryy) * (1.0 - 9.0 * dirzz);
    out[28] = (1155.0 / PI).sqrt() / 4.0 * dirxy * dir.z * (3.0 * dirzz - 1.0);
    out[29] = (165.0 / PI).sqrt() / 16.0 * dir.y * (14.0 * dirzz - 21.0 * dirzzzz - 1.0);
    out[30] = (11.0 / PI).sqrt() / 16.0 * dir.z * (63.0 * dirzzzz - 70.0 * dirzz + 15.0);
    out[31] = (165.0 / PI).sqrt() / 16.0 * dir.x * (14.0 * dirzz - 21.0 * dirzzzz - 1.0);
    out[32] = (1155.0 / PI).sqrt() / 8.0 * dir.z * (dirxx - diryy) * (3.0 * dirzz - 1.0);
    out[33] = (770.0 / PI).sqrt() / 32.0 * dir.x * (dirxx - 3.0 * diryy) * (1.0 - 9.0 * dirzz);
    out[34] = 3.0 / 16.0 * (385.0 / PI).sqrt() * dir.z * (dirxxxx - 6.0 * dirxyxy + diryyyy);
    out[35] =
        -3.0 / 32.0 * (154.0 / PI).sqrt() * dir.x * (dirxxxx - 10.0 * dirxyxy + 5.0 * diryyyy);
}

/// `D3DXSHEvalDirectionalLight`.
pub fn sh_eval_directional_light(order: u32, dir: Vec3, intensity: [f32; 3], out: [&mut [f32]; 3]) {
    let mut scale = 0.75;
    if order > 2 {
        scale += 5.0 / 16.0;
    }
    if order > 4 {
        scale -= 3.0 / 32.0;
    }
    scale /= PI;
    sh_eval_direction(out[0], order, dir);
    for j in 0..(order * order) as usize {
        let temp = out[0][j] / scale;
        out[0][j] = intensity[0] * temp;
        out[1][j] = intensity[1] * temp;
        out[2][j] = intensity[2] * temp;
    }
}

/// `D3DXSHEvalConeLight`.
pub fn sh_eval_cone_light(
    order: u32,
    dir: Vec3,
    radius: f32,
    intensity: [f32; 3],
    out: [&mut [f32]; 3],
) {
    if radius <= 0.0 {
        sh_eval_directional_light(order, dir, intensity, out);
        return;
    }
    let bounded_order = order.min(6);
    let clamped_angle = if radius > PI / 2.0 { PI / 2.0 } else { radius };
    let norm = clamped_angle.sin() * clamped_angle.sin();
    let mut cap = [0.0; 6];
    weighted_cap_integral(&mut cap, bounded_order, radius);
    sh_eval_direction(out[0], bounded_order, dir);
    for (i, cap_value) in cap.iter().copied().enumerate().take(bounded_order as usize) {
        let scale = cap_value / norm;
        for j in 0..2 * i + 1 {
            let index = i * i + j;
            let temp = out[0][index] * scale;
            out[0][index] = temp * intensity[0];
            out[1][index] = temp * intensity[1];
            out[2][index] = temp * intensity[2];
        }
    }
}

/// `D3DXSHEvalHemisphereLight`.
pub fn sh_eval_hemisphere_light(
    order: u32,
    dir: Vec3,
    top: Color,
    bottom: Color,
    out: [&mut [f32]; 3],
) {
    let mut temp = [0.0; 4];
    sh_eval_direction(&mut temp, 2, dir);
    let colors = [[top.r, bottom.r], [top.g, bottom.g], [top.b, bottom.b]];
    for (channel, dst) in out.into_iter().enumerate() {
        let a = [
            (colors[channel][0] + colors[channel][1]) * 3.0 * PI,
            (colors[channel][0] - colors[channel][1]) * PI,
        ];
        for i in 0..order as usize {
            for j in 0..2 * i + 1 {
                dst[i * i + j] = if i < 2 { temp[i * i + j] * a[i] } else { 0.0 };
            }
        }
    }
}

/// `D3DXSHEvalSphericalLight`.
pub fn sh_eval_spherical_light(
    order: u32,
    dir: Vec3,
    mut radius: f32,
    intensity: [f32; 3],
    out: [&mut [f32]; 3],
) {
    let bounded_order = order.min(6);
    if radius < 0.0 {
        radius = -radius;
    }
    let dist = (dir.x * dir.x + dir.y * dir.y + dir.z * dir.z).sqrt();
    let angle = if dist <= radius {
        PI / 2.0
    } else {
        (radius / dist).asin()
    };
    let mut cap = [0.0; 6];
    weighted_cap_integral(&mut cap, bounded_order, angle);
    let normal = if dist == 0.0 {
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    } else {
        Vec3 {
            x: dir.x / dist,
            y: dir.y / dist,
            z: dir.z / dist,
        }
    };
    sh_eval_direction(out[0], bounded_order, normal);
    for (i, cap_value) in cap.iter().copied().enumerate().take(bounded_order as usize) {
        for j in 0..2 * i + 1 {
            let index = i * i + j;
            let temp = out[0][index] * cap_value;
            out[0][index] = temp * intensity[0];
            out[1][index] = temp * intensity[1];
            out[2][index] = temp * intensity[2];
        }
    }
}

/// `D3DXSHMultiply2`.
pub fn sh_multiply2(out: &mut [f32], a: &[f32], b: &[f32]) {
    let ta = 0.28209479 * a[0];
    let tb = 0.28209479 * b[0];
    out[0] = 0.28209479 * sh_dot(2, a, b);
    out[1] = ta * b[1] + tb * a[1];
    out[2] = ta * b[2] + tb * a[2];
    out[3] = ta * b[3] + tb * a[3];
}

/// `D3DXSHMultiply3`.
pub fn sh_multiply3(out: &mut [f32], a: &[f32], b: &[f32]) {
    let mut t;
    let mut ta;
    let mut tb;
    out[0] = 0.28209479 * a[0] * b[0];
    ta = 0.28209479 * a[0] - 0.12615663 * a[6] - 0.21850969 * a[8];
    tb = 0.28209479 * b[0] - 0.12615663 * b[6] - 0.21850969 * b[8];
    out[1] = ta * b[1] + tb * a[1];
    t = a[1] * b[1];
    out[0] += 0.28209479 * t;
    out[6] = -0.12615663 * t;
    out[8] = -0.21850969 * t;
    ta = 0.21850969 * a[5];
    tb = 0.21850969 * b[5];
    out[1] += ta * b[2] + tb * a[2];
    out[2] = ta * b[1] + tb * a[1];
    t = a[1] * b[2] + a[2] * b[1];
    out[5] = 0.21850969 * t;
    ta = 0.21850969 * a[4];
    tb = 0.21850969 * b[4];
    out[1] += ta * b[3] + tb * a[3];
    out[3] = ta * b[1] + tb * a[1];
    t = a[1] * b[3] + a[3] * b[1];
    out[4] = 0.21850969 * t;
    ta = 0.28209480 * a[0] + 0.25231326 * a[6];
    tb = 0.28209480 * b[0] + 0.25231326 * b[6];
    out[2] += ta * b[2] + tb * a[2];
    t = a[2] * b[2];
    out[0] += 0.28209480 * t;
    out[6] += 0.25231326 * t;
    ta = 0.21850969 * a[7];
    tb = 0.21850969 * b[7];
    out[2] += ta * b[3] + tb * a[3];
    out[3] += ta * b[2] + tb * a[2];
    t = a[2] * b[3] + a[3] * b[2];
    out[7] = 0.21850969 * t;
    ta = 0.28209479 * a[0] - 0.12615663 * a[6] + 0.21850969 * a[8];
    tb = 0.28209479 * b[0] - 0.12615663 * b[6] + 0.21850969 * b[8];
    out[3] += ta * b[3] + tb * a[3];
    t = a[3] * b[3];
    out[0] += 0.28209479 * t;
    out[6] -= 0.12615663 * t;
    out[8] += 0.21850969 * t;
    ta = 0.28209479 * a[0] - 0.18022375 * a[6];
    tb = 0.28209479 * b[0] - 0.18022375 * b[6];
    out[4] += ta * b[4] + tb * a[4];
    t = a[4] * b[4];
    out[0] += 0.28209479 * t;
    out[6] -= 0.18022375 * t;
    ta = 0.15607835 * a[7];
    tb = 0.15607835 * b[7];
    out[4] += ta * b[5] + tb * a[5];
    out[5] += ta * b[4] + tb * a[4];
    t = a[4] * b[5] + a[5] * b[4];
    out[7] += 0.15607835 * t;
    ta = 0.28209479 * a[0] + 0.09011188 * a[6] - 0.15607835 * a[8];
    tb = 0.28209479 * b[0] + 0.09011188 * b[6] - 0.15607835 * b[8];
    out[5] += ta * b[5] + tb * a[5];
    t = a[5] * b[5];
    out[0] += 0.28209479 * t;
    out[6] += 0.09011188 * t;
    out[8] -= 0.15607835 * t;
    ta = 0.28209480 * a[0];
    tb = 0.28209480 * b[0];
    out[6] += ta * b[6] + tb * a[6];
    t = a[6] * b[6];
    out[0] += 0.28209480 * t;
    out[6] += 0.18022376 * t;
    ta = 0.28209479 * a[0] + 0.09011188 * a[6] + 0.15607835 * a[8];
    tb = 0.28209479 * b[0] + 0.09011188 * b[6] + 0.15607835 * b[8];
    out[7] += ta * b[7] + tb * a[7];
    t = a[7] * b[7];
    out[0] += 0.28209479 * t;
    out[6] += 0.09011188 * t;
    out[8] += 0.15607835 * t;
    ta = 0.28209479 * a[0] - 0.18022375 * a[6];
    tb = 0.28209479 * b[0] - 0.18022375 * b[6];
    out[8] += ta * b[8] + tb * a[8];
    t = a[8] * b[8];
    out[0] += 0.28209479 * t;
    out[6] -= 0.18022375 * t;
}
/// `D3DXSHMultiply4`.
pub fn sh_multiply4(out: &mut [f32], a: &[f32], b: &[f32]) {
    let mut ta: f32;
    let mut tb: f32;
    let mut t: f32;

    out[0] = 0.28209479 * a[0] * b[0];

    ta = 0.28209479 * a[0] - 0.12615663 * a[6] - 0.21850969 * a[8];
    tb = 0.28209479 * b[0] - 0.12615663 * b[6] - 0.21850969 * b[8];
    out[1] = ta * b[1] + tb * a[1];
    t = a[1] * b[1];
    out[0] += 0.28209479 * t;
    out[6] = -0.12615663 * t;
    out[8] = -0.21850969 * t;

    ta = 0.21850969 * a[3] - 0.05839917 * a[13] - 0.22617901 * a[15];
    tb = 0.21850969 * b[3] - 0.05839917 * b[13] - 0.22617901 * b[15];
    out[1] += ta * b[4] + tb * a[4];
    out[4] = ta * b[1] + tb * a[1];
    t = a[1] * b[4] + a[4] * b[1];
    out[3] = 0.21850969 * t;
    out[13] = -0.05839917 * t;
    out[15] = -0.22617901 * t;

    ta = 0.21850969 * a[2] - 0.14304817 * a[12] - 0.18467439 * a[14];
    tb = 0.21850969 * b[2] - 0.14304817 * b[12] - 0.18467439 * b[14];
    out[1] += ta * b[5] + tb * a[5];
    out[5] = ta * b[1] + tb * a[1];
    t = a[1] * b[5] + a[5] * b[1];
    out[2] = 0.21850969 * t;
    out[12] = -0.14304817 * t;
    out[14] = -0.18467439 * t;

    ta = 0.20230066 * a[11];
    tb = 0.20230066 * b[11];
    out[1] += ta * b[6] + tb * a[6];
    out[6] += ta * b[1] + tb * a[1];
    t = a[1] * b[6] + a[6] * b[1];
    out[11] = 0.20230066 * t;

    ta = 0.22617901 * a[9] + 0.05839917 * a[11];
    tb = 0.22617901 * b[9] + 0.05839917 * b[11];
    out[1] += ta * b[8] + tb * a[8];
    out[8] += ta * b[1] + tb * a[1];
    t = a[1] * b[8] + a[8] * b[1];
    out[9] = 0.22617901 * t;
    out[11] += 0.05839917 * t;

    ta = 0.28209480 * a[0] + 0.25231326 * a[6];
    tb = 0.28209480 * b[0] + 0.25231326 * b[6];
    out[2] += ta * b[2] + tb * a[2];
    t = a[2] * b[2];
    out[0] += 0.28209480 * t;
    out[6] += 0.25231326 * t;

    ta = 0.24776671 * a[12];
    tb = 0.24776671 * b[12];
    out[2] += ta * b[6] + tb * a[6];
    out[6] += ta * b[2] + tb * a[2];
    t = a[2] * b[6] + a[6] * b[2];
    out[12] += 0.24776671 * t;

    ta = 0.28209480 * a[0] - 0.12615663 * a[6] + 0.21850969 * a[8];
    tb = 0.28209480 * b[0] - 0.12615663 * b[6] + 0.21850969 * b[8];
    out[3] += ta * b[3] + tb * a[3];
    t = a[3] * b[3];
    out[0] += 0.28209480 * t;
    out[6] -= 0.12615663 * t;
    out[8] += 0.21850969 * t;

    ta = 0.20230066 * a[13];
    tb = 0.20230066 * b[13];
    out[3] += ta * b[6] + tb * a[6];
    out[6] += ta * b[3] + tb * a[3];
    t = a[3] * b[6] + a[6] * b[3];
    out[13] += 0.20230066 * t;

    ta = 0.21850969 * a[2] - 0.14304817 * a[12] + 0.18467439 * a[14];
    tb = 0.21850969 * b[2] - 0.14304817 * b[12] + 0.18467439 * b[14];
    out[3] += ta * b[7] + tb * a[7];
    out[7] = ta * b[3] + tb * a[3];
    t = a[3] * b[7] + a[7] * b[3];
    out[2] += 0.21850969 * t;
    out[12] -= 0.14304817 * t;
    out[14] += 0.18467439 * t;

    ta = -0.05839917 * a[13] + 0.22617901 * a[15];
    tb = -0.05839917 * b[13] + 0.22617901 * b[15];
    out[3] += ta * b[8] + tb * a[8];
    out[8] += ta * b[3] + tb * a[3];
    t = a[3] * b[8] + a[8] * b[3];
    out[13] -= 0.05839917 * t;
    out[15] += 0.22617901 * t;

    ta = 0.28209479 * a[0] - 0.18022375 * a[6];
    tb = 0.28209479 * b[0] - 0.18022375 * b[6];
    out[4] += ta * b[4] + tb * a[4];
    t = a[4] * b[4];
    out[0] += 0.28209479 * t;
    out[6] -= 0.18022375 * t;

    ta = 0.15607835 * a[7];
    tb = 0.15607835 * b[7];
    out[4] += ta * b[5] + tb * a[5];
    out[5] += ta * b[4] + tb * a[4];
    t = a[4] * b[5] + a[5] * b[4];
    out[7] += 0.15607835 * t;

    ta = 0.22617901 * a[3] - 0.09403160 * a[13];
    tb = 0.22617901 * b[3] - 0.09403160 * b[13];
    out[4] += ta * b[9] + tb * a[9];
    out[9] += ta * b[4] + tb * a[4];
    t = a[4] * b[9] + a[9] * b[4];
    out[3] += 0.22617901 * t;
    out[13] -= 0.09403160 * t;

    ta = 0.18467439 * a[2] - 0.18806319 * a[12];
    tb = 0.18467439 * b[2] - 0.18806319 * b[12];
    out[4] += ta * b[10] + tb * a[10];
    out[10] = ta * b[4] + tb * a[4];
    t = a[4] * b[10] + a[10] * b[4];
    out[2] += 0.18467439 * t;
    out[12] -= 0.18806319 * t;

    ta = -0.05839917 * a[3] + 0.14567312 * a[13] + 0.09403160 * a[15];
    tb = -0.05839917 * b[3] + 0.14567312 * b[13] + 0.09403160 * b[15];
    out[4] += ta * b[11] + tb * a[11];
    out[11] += ta * b[4] + tb * a[4];
    t = a[4] * b[11] + a[11] * b[4];
    out[3] -= 0.05839917 * t;
    out[13] += 0.14567312 * t;
    out[15] += 0.09403160 * t;

    ta = 0.28209479 * a[0] + 0.09011186 * a[6] - 0.15607835 * a[8];
    tb = 0.28209479 * b[0] + 0.09011186 * b[6] - 0.15607835 * b[8];
    out[5] += ta * b[5] + tb * a[5];
    t = a[5] * b[5];
    out[0] += 0.28209479 * t;
    out[6] += 0.09011186 * t;
    out[8] -= 0.15607835 * t;

    ta = 0.14867701 * a[14];
    tb = 0.14867701 * b[14];
    out[5] += ta * b[9] + tb * a[9];
    out[9] += ta * b[5] + tb * a[5];
    t = a[5] * b[9] + a[9] * b[5];
    out[14] += 0.14867701 * t;

    ta = 0.18467439 * a[3] + 0.11516472 * a[13] - 0.14867701 * a[15];
    tb = 0.18467439 * b[3] + 0.11516472 * b[13] - 0.14867701 * b[15];
    out[5] += ta * b[10] + tb * a[10];
    out[10] += ta * b[5] + tb * a[5];
    t = a[5] * b[10] + a[10] * b[5];
    out[3] += 0.18467439 * t;
    out[13] += 0.11516472 * t;
    out[15] -= 0.14867701 * t;

    ta = 0.23359668 * a[2] + 0.05947080 * a[12] - 0.11516472 * a[14];
    tb = 0.23359668 * b[2] + 0.05947080 * b[12] - 0.11516472 * b[14];
    out[5] += ta * b[11] + tb * a[11];
    out[11] += ta * b[5] + tb * a[5];
    t = a[5] * b[11] + a[11] * b[5];
    out[2] += 0.23359668 * t;
    out[12] += 0.05947080 * t;
    out[14] -= 0.11516472 * t;

    ta = 0.28209479 * a[0];
    tb = 0.28209479 * b[0];
    out[6] += ta * b[6] + tb * a[6];
    t = a[6] * b[6];
    out[0] += 0.28209479 * t;
    out[6] += 0.18022376 * t;

    ta = 0.09011186 * a[6] + 0.28209479 * a[0] + 0.15607835 * a[8];
    tb = 0.09011186 * b[6] + 0.28209479 * b[0] + 0.15607835 * b[8];
    out[7] += ta * b[7] + tb * a[7];
    t = a[7] * b[7];
    out[6] += 0.09011186 * t;
    out[0] += 0.28209479 * t;
    out[8] += 0.15607835 * t;

    ta = 0.14867701 * a[9] + 0.18467439 * a[1] + 0.11516472 * a[11];
    tb = 0.14867701 * b[9] + 0.18467439 * b[1] + 0.11516472 * b[11];
    out[7] += ta * b[10] + tb * a[10];
    out[10] += ta * b[7] + tb * a[7];
    t = a[7] * b[10] + a[10] * b[7];
    out[9] += 0.14867701 * t;
    out[1] += 0.18467439 * t;
    out[11] += 0.11516472 * t;

    ta = 0.05947080 * a[12] + 0.23359668 * a[2] + 0.11516472 * a[14];
    tb = 0.05947080 * b[12] + 0.23359668 * b[2] + 0.11516472 * b[14];
    out[7] += ta * b[13] + tb * a[13];
    out[13] += ta * b[7] + tb * a[7];
    t = a[7] * b[13] + a[13] * b[7];
    out[12] += 0.05947080 * t;
    out[2] += 0.23359668 * t;
    out[14] += 0.11516472 * t;

    ta = 0.14867701 * a[15];
    tb = 0.14867701 * b[15];
    out[7] += ta * b[14] + tb * a[14];
    out[14] += ta * b[7] + tb * a[7];
    t = a[7] * b[14] + a[14] * b[7];
    out[15] += 0.14867701 * t;

    ta = 0.28209479 * a[0] - 0.18022375 * a[6];
    tb = 0.28209479 * b[0] - 0.18022375 * b[6];
    out[8] += ta * b[8] + tb * a[8];
    t = a[8] * b[8];
    out[0] += 0.28209479 * t;
    out[6] -= 0.18022375 * t;

    ta = -0.09403160 * a[11];
    tb = -0.09403160 * b[11];
    out[8] += ta * b[9] + tb * a[9];
    out[9] += ta * b[8] + tb * a[8];
    t = a[8] * b[9] + a[9] * b[8];
    out[11] -= 0.09403160 * t;

    ta = -0.09403160 * a[15];
    tb = -0.09403160 * b[15];
    out[8] += ta * b[13] + tb * a[13];
    out[13] += ta * b[8] + tb * a[8];
    t = a[8] * b[13] + a[13] * b[8];
    out[15] -= 0.09403160 * t;

    ta = 0.18467439 * a[2] - 0.18806319 * a[12];
    tb = 0.18467439 * b[2] - 0.18806319 * b[12];
    out[8] += ta * b[14] + tb * a[14];
    out[14] += ta * b[8] + tb * a[8];
    t = a[8] * b[14] + a[14] * b[8];
    out[2] += 0.18467439 * t;
    out[12] -= 0.18806319 * t;

    ta = -0.21026104 * a[6] + 0.28209479 * a[0];
    tb = -0.21026104 * b[6] + 0.28209479 * b[0];
    out[9] += ta * b[9] + tb * a[9];
    t = a[9] * b[9];
    out[6] -= 0.21026104 * t;
    out[0] += 0.28209479 * t;

    ta = 0.28209479 * a[0];
    tb = 0.28209479 * b[0];
    out[10] += ta * b[10] + tb * a[10];
    t = a[10] * b[10];
    out[0] += 0.28209479 * t;

    ta = 0.28209479 * a[0] + 0.12615663 * a[6] - 0.14567312 * a[8];
    tb = 0.28209479 * b[0] + 0.12615663 * b[6] - 0.14567312 * b[8];
    out[11] += ta * b[11] + tb * a[11];
    t = a[11] * b[11];
    out[0] += 0.28209479 * t;
    out[6] += 0.12615663 * t;
    out[8] -= 0.14567312 * t;

    ta = 0.28209479 * a[0] + 0.16820885 * a[6];
    tb = 0.28209479 * b[0] + 0.16820885 * b[6];
    out[12] += ta * b[12] + tb * a[12];
    t = a[12] * b[12];
    out[0] += 0.28209479 * t;
    out[6] += 0.16820885 * t;

    ta = 0.28209479 * a[0] + 0.14567312 * a[8] + 0.12615663 * a[6];
    tb = 0.28209479 * b[0] + 0.14567312 * b[8] + 0.12615663 * b[6];
    out[13] += ta * b[13] + tb * a[13];
    t = a[13] * b[13];
    out[0] += 0.28209479 * t;
    out[8] += 0.14567312 * t;
    out[6] += 0.12615663 * t;

    ta = 0.28209479 * a[0];
    tb = 0.28209479 * b[0];
    out[14] += ta * b[14] + tb * a[14];
    t = a[14] * b[14];
    out[0] += 0.28209479 * t;

    ta = 0.28209479 * a[0] - 0.21026104 * a[6];
    tb = 0.28209479 * b[0] - 0.21026104 * b[6];
    out[15] += ta * b[15] + tb * a[15];
    t = a[15] * b[15];
    out[0] += 0.28209479 * t;
    out[6] -= 0.21026104 * t;
}

fn rotate_x(out: &mut [f32; 36], order: u32, a: f32, input: &[f32; 36]) {
    out[0] = input[0];
    out[1] = a * input[2];
    out[2] = -a * input[1];
    out[3] = input[3];
    out[4] = a * input[7];
    out[5] = -input[5];
    out[6] = -0.5 * input[6] - 0.8660253882 * input[8];
    out[7] = -a * input[4];
    out[8] = -0.8660253882 * input[6] + 0.5 * input[8];
    out[9] = -a * 0.7905694842 * input[12] + a * 0.6123724580 * input[14];
    out[10] = -input[10];
    out[11] = -a * 0.6123724580 * input[12] - a * 0.7905694842 * input[14];
    out[12] = a * 0.7905694842 * input[9] + a * 0.6123724580 * input[11];
    out[13] = -0.25 * input[13] - 0.9682458639 * input[15];
    out[14] = -a * 0.6123724580 * input[9] + a * 0.7905694842 * input[11];
    out[15] = -0.9682458639 * input[13] + 0.25 * input[15];
    if order == 4 {
        return;
    }
    out[16] = -a * 0.9354143739 * input[21] + a * 0.3535533845 * input[23];
    out[17] = -0.75 * input[17] + 0.6614378095 * input[19];
    out[18] = -a * 0.3535533845 * input[21] - a * 0.9354143739 * input[23];
    out[19] = 0.6614378095 * input[17] + 0.75 * input[19];
    out[20] = 0.375 * input[20] + 0.5590170026 * input[22] + 0.7395099998 * input[24];
    out[21] = a * 0.9354143739 * input[16] + a * 0.3535533845 * input[18];
    out[22] = 0.5590170026 * input[20] + 0.5 * input[22] - 0.6614378691 * input[24];
    out[23] = -a * 0.3535533845 * input[16] + a * 0.9354143739 * input[18];
    out[24] = 0.7395099998 * input[20] - 0.6614378691 * input[22] + 0.125 * input[24];
    if order == 5 {
        return;
    }
    out[25] =
        a * 0.7015607357 * input[30] - a * 0.6846531630 * input[32] + a * 0.1976423711 * input[34];
    out[26] = -0.5 * input[26] + 0.8660253882 * input[28];
    out[27] =
        a * 0.5229125023 * input[30] + a * 0.3061861992 * input[32] - a * 0.7954951525 * input[34];
    out[28] = 0.8660253882 * input[26] + 0.5 * input[28];
    out[29] =
        a * 0.4841229022 * input[30] + a * 0.6614378691 * input[32] + a * 0.5728219748 * input[34];
    out[30] =
        -a * 0.7015607357 * input[25] - a * 0.5229125023 * input[27] - a * 0.4841229022 * input[29];
    out[31] = 0.125 * input[31] + 0.4050463140 * input[33] + 0.9057110548 * input[35];
    out[32] =
        a * 0.6846531630 * input[25] - a * 0.3061861992 * input[27] - a * 0.6614378691 * input[29];
    out[33] = 0.4050463140 * input[31] + 0.8125 * input[33] - 0.4192627370 * input[35];
    out[34] =
        -a * 0.1976423711 * input[25] + a * 0.7954951525 * input[27] - a * 0.5728219748 * input[29];
    out[35] = 0.9057110548 * input[31] - 0.4192627370 * input[33] + 0.0624999329 * input[35];
}

/// `D3DXSHRotateZ`.
///
/// Wine sets each band's center coefficient to zero when `in == out`. Here
/// `out` is `&mut [f32]` and `input` is `&[f32]`, so the two cannot alias; the
/// port follows Wine's non-aliased path, copying each center coefficient.
pub fn sh_rotate_z(out: &mut [f32], mut order: u32, angle: f32, input: &[f32]) {
    order = order.clamp(2, 6);
    out[0] = input[0];
    let mut sum = 0usize;
    for i in 1..order as usize {
        let c = (i as f32 * angle).cos();
        let s = (i as f32 * angle).sin();
        sum += i * 2;
        out[sum - i] = c * input[sum - i];
        out[sum - i] += s * input[sum + i];
        for j in (1..i).rev() {
            out[sum - j] = (j as f32 * angle).cos() * input[sum - j];
            out[sum - j] += (j as f32 * angle).sin() * input[sum + j];
        }
        out[sum] = input[sum];
        for j in 1..i {
            out[sum + j] = -(j as f32 * angle).sin() * input[sum - j];
            out[sum + j] += (j as f32 * angle).cos() * input[sum + j];
        }
        out[sum + i] = -s * input[sum - i];
        out[sum + i] += c * input[sum + i];
    }
}

/// `D3DXSHRotate`.
pub fn sh_rotate(out: &mut [f32], order: u32, matrix: Matrix, input: &[f32]) {
    out[0] = input[0];
    if !(2..=6).contains(&order) {
        return;
    }
    if order <= 3 {
        let m = matrix.m;
        out[1] = m[1][1] * input[1] - m[2][1] * input[2] + m[0][1] * input[3];
        out[2] = -m[1][2] * input[1] + m[2][2] * input[2] - m[0][2] * input[3];
        out[3] = m[1][0] * input[1] - m[2][0] * input[2] + m[0][0] * input[3];
        if order == 3 {
            let coeff = [
                m[1][0] * m[0][0],
                m[1][1] * m[0][1],
                m[1][1] * m[2][1],
                m[1][0] * m[2][0],
                m[2][0] * m[2][0],
                m[2][1] * m[2][1],
                m[0][0] * m[2][0],
                m[0][1] * m[2][1],
                m[0][1] * m[0][1],
                m[1][0] * m[1][0],
                m[1][1] * m[1][1],
                m[0][0] * m[0][0],
            ];
            out[4] = (m[1][1] * m[0][0] + m[0][1] * m[1][0]) * input[4];
            out[4] -= (m[1][0] * m[2][1] + m[1][1] * m[2][0]) * input[5];
            out[4] += 1.7320508076 * m[2][0] * m[2][1] * input[6];
            out[4] -= (m[0][1] * m[2][0] + m[0][0] * m[2][1]) * input[7];
            out[4] += (m[0][0] * m[0][1] - m[1][0] * m[1][1]) * input[8];
            out[5] = (m[1][1] * m[2][2] + m[1][2] * m[2][1]) * input[5];
            out[5] -= (m[1][1] * m[0][2] + m[1][2] * m[0][1]) * input[4];
            out[5] -= 1.7320508076 * m[2][2] * m[2][1] * input[6];
            out[5] += (m[0][2] * m[2][1] + m[0][1] * m[2][2]) * input[7];
            out[5] -= (m[0][1] * m[0][2] - m[1][1] * m[1][2]) * input[8];
            out[6] = (m[2][2] * m[2][2] - 0.5 * (coeff[4] + coeff[5])) * input[6];
            out[6] -= (0.5773502692 * (coeff[0] + coeff[1]) - 1.1547005384 * m[1][2] * m[0][2])
                * input[4];
            out[6] += (0.5773502692 * (coeff[2] + coeff[3]) - 1.1547005384 * m[1][2] * m[2][2])
                * input[5];
            out[6] += (0.5773502692 * (coeff[6] + coeff[7]) - 1.1547005384 * m[0][2] * m[2][2])
                * input[7];
            out[6] += (0.2886751347 * (coeff[9] - coeff[8] + coeff[10] - coeff[11])
                - 0.5773502692 * (m[1][2] * m[1][2] - m[0][2] * m[0][2]))
                * input[8];
            out[7] = (m[0][0] * m[2][2] + m[0][2] * m[2][0]) * input[7];
            out[7] -= (m[1][0] * m[0][2] + m[1][2] * m[0][0]) * input[4];
            out[7] += (m[1][0] * m[2][2] + m[1][2] * m[2][0]) * input[5];
            out[7] -= 1.7320508076 * m[2][2] * m[2][0] * input[6];
            out[7] -= (m[0][0] * m[0][2] - m[1][0] * m[1][2]) * input[8];
            out[8] = 0.5 * (coeff[11] - coeff[8] - coeff[9] + coeff[10]) * input[8];
            out[8] += (coeff[0] - coeff[1]) * input[4];
            out[8] += (coeff[2] - coeff[3]) * input[5];
            out[8] += 0.86602540 * (coeff[4] - coeff[5]) * input[6];
            out[8] += (coeff[7] - coeff[6]) * input[7];
        }
        return;
    }
    let m = matrix.m;
    let (alpha, beta, gamma) = if m[2][2].abs() != 1.0 {
        let sinb = (1.0 - m[2][2] * m[2][2]).sqrt();
        (
            (m[2][1] / sinb).atan2(m[2][0] / sinb),
            sinb.atan2(m[2][2]),
            (m[1][2] / sinb).atan2(-m[0][2] / sinb),
        )
    } else {
        (m[0][1].atan2(m[0][0]), 0.0, 0.0)
    };
    let mut temp = [0.0; 36];
    let mut temp1 = [0.0; 36];
    sh_rotate_z(&mut temp, order, gamma, input);
    rotate_x(&mut temp1, order, 1.0, &temp);
    sh_rotate_z(&mut temp, order, beta, &temp1);
    rotate_x(&mut temp1, order, -1.0, &temp);
    sh_rotate_z(out, order, alpha, &temp1);
}

/// `D3DXSHScale`.
pub fn sh_scale(out: &mut [f32], order: u32, a: &[f32], scale: f32) {
    for i in 0..(order * order) as usize {
        out[i] = a[i] * scale;
    }
}
