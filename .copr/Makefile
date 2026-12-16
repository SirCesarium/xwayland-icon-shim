srpm:
	set -eux; \
	version="$$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"; \
	spec="$(if $(spec),$(spec),packaging/xwayland-icon-shim.spec)"; \
	work="$$(mktemp -d)"; \
	trap 'rm -rf "$$work"' EXIT; \
	sed "s/^Version:.*/Version:        $${version}/" "$$spec" > "$$work/xwayland-icon-shim.spec"; \
	dnf -y install curl rpm-build; \
	curl -fsSL -o "$(outdir)/xwayland-icon-shim-$${version}.tar.gz" \
		"https://github.com/SirCesarium/xwayland-icon-shim/archive/refs/tags/v$${version}.tar.gz"; \
	rpmbuild -bs "$$work/xwayland-icon-shim.spec" \
		--define "_sourcedir $(outdir)" \
		--define "_srcrpmdir $(outdir)"
