// Incrusta el icono en el .exe de Windows (cargo-packager no lo hace); en Linux no hace nada.
fn main() {
    println!("cargo:rerun-if-changed=iconos/icon.ico");
    #[cfg(windows)]
    {
        let mut recurso = winresource::WindowsResource::new();
        recurso.set_icon("iconos/icon.ico");
        recurso.compile().expect("no se pudo incrustar el icono");
    }
}
