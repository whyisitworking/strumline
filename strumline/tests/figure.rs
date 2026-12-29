use strumline::figure::{Figure, choose};

#[test]
fn the_figure_fits_the_number_of_strums() {
    assert_eq!(choose(726, 6), Some((1, 6)));
    assert_eq!(choose(243, 6), Some((1, 5)));
    assert_eq!(choose(81, 6), Some((1, 4)));
    assert_eq!(choose(80, 6), None);
    assert_eq!(choose(907, 6), Some((11, 4)));
    for strums in 81..=2000 {
        let (heads, order) = choose(strums, 6).unwrap();
        let steps = Figure::new(heads, order).steps();
        assert!(steps <= strums + 6 && steps as f64 > 0.7 * strums as f64, "{strums}: {steps}");
    }
}

#[test]
fn a_figure_is_one_clean_line() {
    for (heads, order) in [(1, 5), (1, 6), (3, 3), (4, 5), (11, 4), (24, 3)] {
        let points = Figure::new(heads, order).points;
        assert_eq!(points.len(), heads * 3usize.pow(order) + 1);
        let far = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        assert!(points.windows(2).all(|w| (far(w[0], w[1]) - 1.0).abs() < 1e-6));
        let closed = far(points[0], points[points.len() - 1]) < 1e-6;
        assert_eq!(closed, heads > 1, "{heads} heads");
        let open = &points[..points.len() - closed as usize];
        let nearest = (0..open.len()).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| far(open[i], open[j])).fold(9.0, f64::min);
        assert!(nearest > 0.5, "{heads} heads of {order}: two corners are {nearest} apart");
    }
}
