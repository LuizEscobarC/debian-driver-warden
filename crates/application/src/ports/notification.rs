pub trait Notifier {
    fn notify(&self, title: &str, message: &str);
}
