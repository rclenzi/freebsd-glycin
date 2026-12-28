PORTNAME=	glycin
DISTVERSION=	2.2.6
CATEGORIES=	graphics gnome
MASTER_SITES=	GNOME
DISTFILES=	${DISTNAME}${EXTRACT_SUFX}
DIST_SUBDIR=	gnome

MAINTAINER=	ports@FreeBSD.org
COMMENT=	Sandboxed image decoding library for GNOME
WWW=		https://gitlab.gnome.org/GNOME/glycin

LICENSE=	LGPL21+ MPL20
LICENSE_COMB=	dual
LICENSE_FILE_LGPL21+ =	${WRKSRC}/LICENSE-LGPL-2.1
LICENSE_FILE_MPL20=	${WRKSRC}/LICENSE-MPL-2.0

LIB_DEPENDS=	libfontconfig.so:x11-fonts/fontconfig \
		libheif.so:graphics/libheif \
		libjxl.so:graphics/libjxl

USES=		cargo compiler:c11 gettext-tools gnome meson pkgconfig \
		python:build,test shebangfix tar:xz vala:build
USE_GNOME=	cairo glib20 gtk40 librsvg2 introspection:build
USE_LDCONFIG=	yes

SHEBANG_FILES=	build-aux/setup-integration-test.py

CARGO_BUILD=	no
CARGO_INSTALL=	no
CARGO_TEST=	no

# Loaders report a panic as an error of the affected image.  The LTO support of
# the ports framework selects panic=abort, which would end the whole loader.
MAKE_ENV=	${CARGO_ENV} \
		CARGO_PROFILE_RELEASE_PANIC=unwind
TEST_ENV=	${MAKE_ENV}

.include <bsd.port.mk>
