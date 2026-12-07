use mpf_d3dx9_36::{box_bound_probe, sphere_bound_probe, Vec3};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3 { x, y, z }
}

#[test]
fn sphere_probe_inside_tangent_miss_and_forward_hit() {
    let center = v(0.0, 0.0, 0.0);
    assert!(
        sphere_bound_probe(center, 1.0, v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0)),
        "a ray starting inside the sphere must hit"
    );
    assert!(
        sphere_bound_probe(center, 1.0, v(-2.0, 1.0, 0.0), v(1.0, 0.0, 0.0)),
        "a ray tangent to the sphere must hit"
    );
    assert!(
        !sphere_bound_probe(center, 1.0, v(-2.0, 2.0, 0.0), v(1.0, 0.0, 0.0)),
        "a ray passing outside the sphere must miss"
    );
    assert!(
        !sphere_bound_probe(center, 1.0, v(2.0, 0.0, 0.0), v(1.0, 0.0, 0.0)),
        "a sphere behind a forward-pointing ray must miss"
    );
    assert!(
        sphere_bound_probe(center, 1.0, v(2.0, 0.0, 0.0), v(-1.0, 0.0, 0.0)),
        "a sphere in front of a backward-facing ray must hit"
    );
}

#[test]
fn box_probe_clips_each_slab_and_rejects_behind_and_disjoint_rays() {
    let min = v(-1.0, -1.0, -1.0);
    let max = v(1.0, 1.0, 1.0);
    assert!(
        box_bound_probe(min, max, v(-2.0, 0.0, 0.0), v(1.0, 0.0, 0.0)),
        "an x-axis ray entering the box face must hit"
    );
    assert!(
        box_bound_probe(min, max, v(0.0, -2.0, 0.0), v(0.0, 1.0, 0.0)),
        "a y-axis ray entering the box face must hit"
    );
    assert!(
        box_bound_probe(min, max, v(0.0, 0.0, -2.0), v(0.0, 0.0, 1.0)),
        "a z-axis ray entering the box face must hit"
    );
    assert!(
        box_bound_probe(min, max, v(2.0, 0.0, 0.0), v(-1.0, 0.0, 0.0)),
        "a negative-x ray starting beyond the box must hit"
    );
    assert!(
        !box_bound_probe(min, max, v(-2.0, 3.0, 0.0), v(1.0, 0.0, 0.0)),
        "a ray passing above the box must miss"
    );
    assert!(
        !box_bound_probe(min, max, v(2.0, 0.0, 0.0), v(1.0, 0.0, 0.0)),
        "a ray pointing away from a box behind it must miss"
    );
    assert!(
        !box_bound_probe(min, max, v(-2.0, 2.0, 0.0), v(1.0, -0.25, 0.0)),
        "a ray whose y slab starts after its x slab ends must miss"
    );

    assert!(
        !box_bound_probe(min, max, v(-2.0, 3.0, 0.0), v(1.0, 1.0, 0.0)),
        "a diagonal ray whose y slab lies behind the origin must miss"
    );
    assert!(
        !box_bound_probe(min, max, v(-5.0, 3.0, 0.0), v(1.0, -2.0, 0.0)),
        "a ray whose x and y intervals are disjoint must miss"
    );
    assert!(
        box_bound_probe(min, max, v(-2.0, -3.0, 0.0), v(1.0, 1.0, 0.0)),
        "a diagonal ray entering through the y-min face must hit"
    );

    assert!(
        box_bound_probe(min, max, v(-3.0, -2.0, 0.0), v(1.0, 1.0, 0.0)),
        "a diagonal ray whose y slab narrows the x interval must hit"
    );
    assert!(
        box_bound_probe(min, max, v(-3.0, -6.0, 0.0), v(1.0, 2.0, 0.0)),
        "a steep diagonal ray whose y slab narrows the interval must hit"
    );
    assert!(
        !box_bound_probe(min, max, v(-2.0, -5.0, 0.0), v(1.0, 1.0, 0.0)),
        "a ray whose y slab starts after its x slab ends must miss"
    );
    assert!(
        !box_bound_probe(min, max, v(-2.0, 0.0, 3.0), v(1.0, 0.0, 1.0)),
        "a ray whose z slab lies behind the origin must miss"
    );
    assert!(
        !box_bound_probe(min, max, v(-2.0, 0.0, 8.0), v(1.0, 0.0, -1.0)),
        "a ray whose z slab starts after its x slab ends must miss"
    );
    assert!(
        !box_bound_probe(min, max, v(-5.0, 0.0, 3.0), v(1.0, 0.0, -2.0)),
        "a ray whose x and z intervals are disjoint must miss"
    );
    assert!(
        !box_bound_probe(min, max, v(-2.0, 0.0, -5.0), v(1.0, 0.0, 1.0)),
        "a ray whose z slab starts after its x slab ends must miss"
    );
}
