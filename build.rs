fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/statra-browser.ico");
        let _ = res.compile();
    }
}
