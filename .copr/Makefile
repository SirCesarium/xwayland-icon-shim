srpm:
	set -eux; \
	version="$$(sed -n 's/^Version:[[:space:]]*//p' packaging/xwayland-icon-shim.spec | head -n1)"; \
	dnf -y install curl rpm-build; \
	curl -fsSL -o "$(outdir)/xwayland-icon-shim-$${version}.tar.gz" \
		"https://github.com/SirCesarium/xwayland-icon-shim/archive/refs/tags/v$${version}.tar.gz"; \
	rpmbuild -bs packaging/xwayland-icon-shim.spec \
		--define "_sourcedir $(outdir)" \
		--define "_srcrpmdir $(outdir)"
