//! The screen brightness with pretended buses: KDE's brightness service when it is
//! on the session bus, else the backlight through logind. Nothing here touches this
//! PC's screen.

use std::sync::Mutex;

use async_trait::async_trait;

use super::{Backlight, Display, KdeScreens, read_light, set_light};

#[derive(Default)]
struct Kde {
    present: bool,
    displays: Option<Vec<Display>>,
    refuse: bool,
    sets: Mutex<Vec<(String, i32, u32)>>,
}

#[async_trait]
impl KdeScreens for Kde {
    async fn present(&self) -> bool {
        self.present
    }
    async fn displays(&self) -> Option<Vec<Display>> {
        self.displays.clone()
    }
    async fn set(&self, name: &str, brightness: i32, flags: u32) -> bool {
        self.sets
            .lock()
            .unwrap()
            .push((name.to_string(), brightness, flags));
        !self.refuse
    }
}

#[derive(Default)]
struct Sys {
    level: Option<f64>,
    sets: Mutex<Vec<f64>>,
}

#[async_trait]
impl Backlight for Sys {
    fn read(&self) -> Option<f64> {
        self.level
    }
    async fn set(&self, value: f64) -> bool {
        self.sets.lock().unwrap().push(value);
        true
    }
}

fn display(name: &str, internal: bool, brightness: i64) -> Display {
    Display {
        name: name.to_string(),
        internal,
        brightness,
        max: 10_000,
    }
}

fn kde_with(displays: Vec<Display>) -> Kde {
    Kde {
        present: true,
        displays: Some(displays),
        ..Kde::default()
    }
}

#[tokio::test]
async fn the_built_in_display_is_read_and_the_first_is_taken_when_none_says_so() {
    let sys = Sys::default();
    let built_in = kde_with(vec![
        display("display2", false, 2_000),
        display("display5", true, 7_500),
    ]);
    assert_eq!(read_light(&built_in, &sys).await, Some(0.75));

    let none_built_in = kde_with(vec![
        display("display2", false, 2_000),
        display("display5", false, 9_000),
    ]);
    assert_eq!(read_light(&none_built_in, &sys).await, Some(0.2));
}

#[tokio::test]
async fn with_kde_present_the_backlight_is_never_asked() {
    let sys = Sys {
        level: Some(0.9),
        ..Sys::default()
    };
    let kde = kde_with(vec![display("display5", true, 5_000)]);
    assert_eq!(read_light(&kde, &sys).await, Some(0.5));
    assert!(set_light(&kde, &sys, 0.4).await);
    assert!(sys.sets.lock().unwrap().is_empty());
}

#[tokio::test]
async fn without_kde_the_backlight_is_read_and_set() {
    let sys = Sys {
        level: Some(0.3),
        ..Sys::default()
    };
    let no_kde = Kde::default();
    assert_eq!(read_light(&no_kde, &sys).await, Some(0.3));
    assert!(set_light(&no_kde, &sys, 0.6).await);
    assert_eq!(*sys.sets.lock().unwrap(), [0.6]);
}

#[tokio::test]
async fn a_set_is_sent_to_the_chosen_display_with_the_flag_that_hides_the_desktops_own_indicator() {
    let sys = Sys::default();
    let kde = kde_with(vec![display("display5", true, 5_000)]);
    assert!(set_light(&kde, &sys, 0.5).await);
    assert_eq!(
        *kde.sets.lock().unwrap(),
        [("display5".to_string(), 5_000, 1)]
    );
}

#[tokio::test]
async fn the_floor_of_five_percent_holds_for_a_set_and_is_not_applied_to_a_read() {
    let sys = Sys::default();
    let kde = kde_with(vec![display("display5", true, 5_000)]);
    assert!(set_light(&kde, &sys, 0.0).await);
    assert!(set_light(&kde, &sys, 1.0).await);
    let sets = kde.sets.lock().unwrap().clone();
    assert_eq!(sets[0].1, 500, "five per cent of 10000");
    assert_eq!(sets[1].1, 10_000);

    let dark = kde_with(vec![display("display5", true, 0)]);
    assert_eq!(read_light(&dark, &sys).await, Some(0.0));
}

#[tokio::test]
async fn when_kde_refuses_nothing_else_is_tried_and_the_set_fails() {
    let sys = Sys::default();
    let refusing = Kde {
        refuse: true,
        ..kde_with(vec![display("display5", true, 5_000)])
    };
    assert!(!set_light(&refusing, &sys, 0.5).await);
    assert!(
        sys.sets.lock().unwrap().is_empty(),
        "no fallback to the backlight"
    );
}

#[tokio::test]
async fn a_display_name_that_is_not_plain_is_never_used() {
    let sys = Sys {
        level: Some(0.2),
        ..Sys::default()
    };
    let odd = kde_with(vec![display("../display5", true, 5_000)]);
    assert_eq!(read_light(&odd, &sys).await, None, "nothing is claimed");
    assert!(!set_light(&odd, &sys, 0.5).await);
    assert!(odd.sets.lock().unwrap().is_empty());
}

#[tokio::test]
async fn when_kde_lists_no_display_nothing_is_claimed_and_nothing_is_set() {
    let sys = Sys {
        level: Some(0.2),
        ..Sys::default()
    };
    let empty = Kde {
        present: true,
        displays: None,
        ..Kde::default()
    };
    assert_eq!(read_light(&empty, &sys).await, None);
    assert!(!set_light(&empty, &sys, 0.5).await);
}
