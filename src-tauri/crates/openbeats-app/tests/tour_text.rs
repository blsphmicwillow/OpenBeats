use openbeats_app::changelog::{rich, Mark};

#[test]
fn keys_bold_and_code_split_into_runs() {
    let runs = rich("Press [[Ctrl]]+[[K]] for **palette**, save `.obeats`.");
    let want = [
        ("Press ", Mark::Plain),
        ("Ctrl", Mark::Key),
        ("+", Mark::Plain),
        ("K", Mark::Key),
        (" for ", Mark::Plain),
        ("palette", Mark::Bold),
        (", save ", Mark::Plain),
        (".obeats", Mark::Code),
        (".", Mark::Plain),
    ];
    assert_eq!(runs.len(), want.len());
    for ((text, mark), (w, m)) in runs.iter().zip(want) {
        assert_eq!((text.as_str(), *mark), (w, m));
    }
}

#[test]
fn an_unclosed_mark_stays_plain() {
    assert_eq!(rich("a [[b"), vec![("a [[b".to_string(), Mark::Plain)]);
}
