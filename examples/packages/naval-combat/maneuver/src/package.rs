use duan::packages::Package;

pub fn package() -> Package {
    duan::packages::collect_package!()
}
