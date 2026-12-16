Name:           xwayland-icon-shim
Version:        0.1.1
Release:        1%{?dist}
Summary:        Give XWayland apps their real icon on Wayland panels

License:        MIT
URL:            https://github.com/SirCesarium/xwayland-icon-shim
Source0:        https://github.com/SirCesarium/xwayland-icon-shim/archive/refs/tags/v%{version}.tar.gz#/%{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  gcc
BuildRequires:  rust

%description
xwayland-icon-shim reads _NET_WM_ICON and WM_CLASS from XWayland windows,
extracts the icon to a PNG and writes a hidden .desktop entry so Wayland
panels can display the real application icon instead of a generic one.

%prep
%autosetup -n %{name}-%{version}

%build
cargo build --release --locked

%install
install -Dpm0755 target/release/%{name} %{buildroot}%{_bindir}/%{name}
install -Dpm0644 packaging/xwayland-icon-shim.service %{buildroot}%{_prefix}/lib/systemd/user/xwayland-icon-shim.service

%files
%license LICENSE
%doc README.md
%{_bindir}/%{name}
%{_prefix}/lib/systemd/user/xwayland-icon-shim.service

%changelog
* Wed Dec 16 2026 Sir Cesarium <239650612+SirCesarium@users.noreply.github.com> - 0.1.1-1
- Initial package
