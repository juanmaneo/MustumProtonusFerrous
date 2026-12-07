//! Pure-math bounding-volume probes from Wine's `dlls/d3dx9_36/math.c`.

use crate::Vec3;

/// `D3DXSphereBoundProbe`.
pub fn sphere_bound_probe(
    center: Vec3,
    radius: f32,
    ray_position: Vec3,
    ray_direction: Vec3,
) -> bool {
    let difference = ray_position.subtract(center);
    let c = difference.dot(difference) - radius * radius;
    if c < 0.0 {
        return true;
    }
    let a = ray_direction.dot(ray_direction);
    let b = difference.dot(ray_direction);
    let d = b * b - a * c;
    d >= 0.0 && (b <= 0.0 || d > b * b)
}

/// `D3DXBoxBoundProbe`, using the ray/slab clipping algorithm in Wine.
pub fn box_bound_probe(min: Vec3, max: Vec3, ray_position: Vec3, ray_direction: Vec3) -> bool {
    let div_x = 1.0 / ray_direction.x;
    let (mut tmin, mut tmax) = if div_x >= 0.0 {
        (
            (min.x - ray_position.x) * div_x,
            (max.x - ray_position.x) * div_x,
        )
    } else {
        (
            (max.x - ray_position.x) * div_x,
            (min.x - ray_position.x) * div_x,
        )
    };
    if tmax < 0.0 {
        return false;
    }

    let div_y = 1.0 / ray_direction.y;
    let (tymin, tymax) = if div_y >= 0.0 {
        (
            (min.y - ray_position.y) * div_y,
            (max.y - ray_position.y) * div_y,
        )
    } else {
        (
            (max.y - ray_position.y) * div_y,
            (min.y - ray_position.y) * div_y,
        )
    };
    if tymax < 0.0 || tmin > tymax || tymin > tmax {
        return false;
    }
    if tymin > tmin {
        tmin = tymin;
    }
    if tymax < tmax {
        tmax = tymax;
    }

    let div_z = 1.0 / ray_direction.z;
    let (tzmin, tzmax) = if div_z >= 0.0 {
        (
            (min.z - ray_position.z) * div_z,
            (max.z - ray_position.z) * div_z,
        )
    } else {
        (
            (max.z - ray_position.z) * div_z,
            (min.z - ray_position.z) * div_z,
        )
    };
    !(tzmax < 0.0 || tmin > tzmax || tzmin > tmax)
}
