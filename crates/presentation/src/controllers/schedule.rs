use crate::cli::ScheduleAction;
use crate::composition;

pub fn run(action: ScheduleAction) -> i32 {
    let use_case = match composition::schedule_analysis() {
        Ok(use_case) => use_case,
        Err(error) => {
            eprintln!("could not locate the executable: {error}");
            return 1;
        }
    };
    let result = match action {
        ScheduleAction::Install => use_case.install().map(|lines| lines.iter().for_each(|l| println!("{l}"))),
        ScheduleAction::Remove => use_case.remove().map(|()| println!("Timer removed.")),
    };
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("schedule: {error}");
            1
        }
    }
}
