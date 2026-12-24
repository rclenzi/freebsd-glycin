PORTNAME=	glycin
DISTVERSION=	2.2.6
CATEGORIES=	graphics gnome
MASTER_SITES=	GNOME
# Not redundant, whatever portlint says: USES=cargo only adds the crates
DISTFILES=	${DISTNAME}${EXTRACT_SUFX}
DIST_SUBDIR=	gnome

MAINTAINER=	ports@FreeBSD.org
COMMENT=	Sandboxed image decoding library for GNOME
WWW=		https://gitlab.gnome.org/GNOME/glycin

LICENSE=	LGPL21+ MPL20
LICENSE_COMB=	dual

LIB_DEPENDS=	libfontconfig.so:x11-fonts/fontconfig \
		libheif.so:graphics/libheif \
		libjxl.so:graphics/libjxl

USES=		cargo compiler:c11 gettext-tools gnome meson pkgconfig tar:xz vala:build
USE_GNOME=	cairo glib20 gtk40 introspection:build librsvg2
USE_LDCONFIG=	yes
SUB_FILES=	pkg-message

# Upstream only sandboxes loaders on Linux and links the decoders into the
# application elsewhere. The patches keep the loaders as separate processes and
# confine them with capsicum(4).
MESON_ARGS=	-Dtests=false \
		-Dintrospection=true \
		-Dvapi=true \
		-Dcapi_docs=false

CARGO_BUILD=	no
CARGO_INSTALL=	no
CARGO_TEST=	no
# Loaders turn a panic into an error for the affected image. The LTO feature
# defaults to aborting, which would take down all images of the process.
CONFIGURE_ENV=	${CARGO_ENV} CARGO_PROFILE_RELEASE_PANIC=unwind
MAKE_ENV=	${CARGO_ENV} CARGO_PROFILE_RELEASE_PANIC=unwind

.include "${.CURDIR}/Makefile.crates"
.include <bsd.port.mk>
