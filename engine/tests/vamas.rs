use labcraft_engine::{file, vamas};

const HEAD: &str = "VAMAS Surface Chemical Analysis Standard Data Transfer Format 1988 May 4\nHere\nIt\nMe\nTest\n0\nNORM";
const BLOCK: &str = "2026\n1\n2\n3\n4\n5\n0\n1\nA comment\nXPS\nMg Ka\n1253.6\n1e37\n1e37\n1e37\n1e37\n1e37\nFAT\n20\n1e37\n1e37\n1e37\n1e37\n1e37\n1e37\n1e37\nN 1s\n\n-1";
const TAIL: &str = "pulse counting\n0.1\n2\n0\n1e37\n1e37\n1e37\n1\nWidth\neV\n0.8";

#[test]
fn a_file_with_two_columns_and_kinetic_energy() {
    let t = format!("{HEAD}\nREGULAR\n1\n0\n0\n0\n0\n0\n1\nN 1s\nFoil\n{BLOCK}\nKinetic Energy\neV\n850\n0.5\n2\nCounts\nd\nTransmission\nd\n{TAIL}\n6\n10\n30\n1\n1\n10\n1\n30\n1\n20\n1\nend of experiment\n");
    let v = vamas::read(&t.replace('\n', "\r\n"), true).unwrap();
    assert_eq!((v.len(), v[0].name.as_str()), (1, "N 1s"));
    assert_eq!((v[0].x.clone(), v[0].y.clone()), (vec![403.6, 403.1, 402.6], vec![10.0, 30.0, 20.0]));
    assert!(v[0].about.contains("Sample: Foil") && v[0].about.contains("binding energy (eV)") && v[0].about.contains("2026-01-02 03:04"), "{}", v[0].about);
    assert_eq!(vamas::read(&t, false).unwrap()[0].x, [850.0, 850.5, 851.0]);
}

/// Scans that are not regular have their energies as the first column.
#[test]
fn an_irregular_scan() {
    let t = format!("{HEAD}\nIRREGULAR\n1\n0\n0\n0\n0\n0\n1\nN 1s\nFoil\n{BLOCK}\n2\nBinding Energy\neV\nCounts\nd\n{TAIL}\n4\n400\n403\n7\n9\n400\n7\n403\n9\nend of experiment");
    let v = vamas::read(&t, true).unwrap();
    assert_eq!((v[0].x.clone(), v[0].y.clone()), (vec![400.0, 403.0], vec![7.0, 9.0]));
}

/// A second block may leave out what is as in the first one.
#[test]
fn parts_given_only_once() {
    let one = |y: &str| format!("Kinetic Energy\neV\n850\n1\n1\nCounts\nd\n{TAIL}\n2\n1\n2\n{y}");
    let t = format!("{HEAD}\nREGULAR\n1\n0\n-2\n9\n12\n0\n0\n0\n2\nFirst\nFoil\n{BLOCK}\n{}\nSecond\nFoil\n{}\n{}\nend of experiment", one("1\n2"), BLOCK.replace("\nXPS\nMg Ka", ""), one("3\n4"));
    let v = vamas::read(&t, false).unwrap();
    assert_eq!((v[1].name.as_str(), v[1].y.clone()), ("Second", vec![3.0, 4.0]));
    assert!(v[1].about.contains("Technique: XPS") && v[1].about.contains("Mg Ka 1253.6 eV"), "{}", v[1].about);
}

#[test]
fn what_is_wrong_is_said() {
    let says = |t: &str| vamas::read(t, true).err().unwrap();
    assert!(says("1,2\n3,4").contains("not a VAMAS file"));
    assert!(says(HEAD).contains("too early"));
    assert!(says(&format!("{HEAD}\nREGULAR\n1\nmany")).contains("Line 10"));
}

#[test]
fn the_example_has_its_four_regions() {
    let v = vamas::read(&file::read("example:xps.vms").unwrap(), true).unwrap();
    assert_eq!(v.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Survey", "Au 4f", "C 1s", "O 1s"]);
    let au = &v[1];
    let top = (0..au.y.len()).max_by(|&a, &b| au.y[a].total_cmp(&au.y[b])).unwrap();
    assert!((au.x[top] - 84.0).abs() < 0.25, "{}", au.x[top]);
}
