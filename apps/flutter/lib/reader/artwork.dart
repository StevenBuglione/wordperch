import 'package:flutter/material.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/cover_light.dart';
import 'collection_chrome.dart';
import 'device_style.dart';
import 'library_session.dart';

Widget linkedJacket(BuildContext context, BookCover cover, {Key? key}) {
  if (MediaQuery.disableAnimationsOf(context)) return cover;
  final chrome = context.dependOnInheritedWidgetOfExactType<CollectionChrome>();
  final source = chrome?.jacketSource;
  return Hero(
    key: key ?? chrome?.sourceKey(cover.book.id),
    tag: source == null ? ('featured', cover.book.id) : (source, cover.book.id),
    transitionOnUserGestures: true,
    createRectTween: (begin, end) => RectTween(begin: begin, end: end),
    child: cover,
  );
}

class BookCover extends StatelessWidget {
  const BookCover(
    this.session,
    this.book,
    this.height, {
    this.lifted = false,
    super.key,
  });
  final bool lifted;
  final LibrarySession session;
  final CatalogBook book;
  final double height;
  @override
  Widget build(BuildContext context) {
    final width = height * (lifted ? .704 : .675);
    final longest = book.title
        .split(' ')
        .fold<int>(1, (n, word) => word.length > n ? word.length : n);
    final size = (width * 1.6 / longest).clamp(0.0, width * .16);
    final fallback = Container(
      padding: EdgeInsets.all(width * .10),
      alignment: Alignment.bottomLeft,
      color: Tones.of(context) == Tones.paper
          ? const Color(0xffe5e1db)
          : const Color(0xff2c2c2e),
      child: text(
        book.title,
        size,
        book: true,
        lines: 5,
        height: 1.15,
        color: muted,
      ),
    );
    final radius = BorderRadius.circular(
      lifted ? (height < 300 ? 8 : 11) : height * .037,
    );
    return RepaintBoundary(
      child: ExcludeSemantics(
        child: Container(
          width: width,
          height: height,
          clipBehavior: Clip.antiAlias,
          decoration: BoxDecoration(
            color: glass,
            borderRadius: radius,
            boxShadow: const [
              BoxShadow(
                color: Colors.black45,
                offset: Offset(0, 12),
                blurRadius: 22,
              ),
            ],
          ),
          foregroundDecoration:
              lifted && width >= 90 && !AccessScope.opaque(context)
              ? BoxDecoration(
                  borderRadius: radius,
                  border: Border.all(color: const Color(0x1fffffff)),
                  gradient: const LinearGradient(
                    stops: [0, .012, .028, .042, .054, .09, .985, 1],
                    colors: [
                      Color(0x3d000000),
                      Color(0x2effffff),
                      Color(0x08000000),
                      Color(0x2e000000),
                      Color(0x1affffff),
                      Color(0x00ffffff),
                      Color(0x00ffffff),
                      Color(0x29000000),
                    ],
                  ),
                )
              : null,
          child: CoverImage(
            session,
            book.id,
            width: width,
            height: height,
            fallback: fallback,
          ),
        ),
      ),
    );
  }
}

class CoverImage extends StatelessWidget {
  const CoverImage(
    this.session,
    this.id, {
    required this.width,
    this.height,
    required this.fallback,
    super.key,
  });
  final LibrarySession session;
  final String id;
  final double width;
  final double? height;
  final Widget fallback;

  @override
  Widget build(BuildContext context) {
    final pixels = MediaQuery.devicePixelRatioOf(context);
    return FutureBuilder(
      key: ValueKey((session, id)),
      future: session.cover(id),
      builder: (c, s) {
        final provider = s.data == null
            ? (s.connectionState == ConnectionState.waiting
                  ? session.lastCover(id)
                  : null)
            : ResizeImage(
                s.data!,
                width: (width * pixels).ceil().clamp(1, 1536),
                height: height == null
                    ? null
                    : (height! * pixels).ceil().clamp(1, 2048),
                policy: ResizeImagePolicy.fit,
              );
        if (provider == null) return fallback;
        return Image(
          image: provider,
          gaplessPlayback: true,
          filterQuality: FilterQuality.low,
          fit: BoxFit.cover,
          excludeFromSemantics: true,
          frameBuilder: (_, child, frame, _) {
            if (frame != null) session.rememberCover(id, provider);
            return child;
          },
          errorBuilder: (_, _, _) => fallback,
        );
      },
    );
  }
}

class BookLight extends StatelessWidget {
  const BookLight(
    this.session,
    this.book,
    this.child, {
    super.key,
    this.dim = .32,
    this.immersive = false,
  });
  final LibrarySession session;
  final CatalogBook? book;
  final Widget child;
  final double dim;
  final bool immersive;
  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
      ColoredBox(color: Tones.of(context).canvas),
      if (book != null &&
          Tones.of(context).isDark &&
          (StyleScope.of(context)?.settings.chrome.enabled('ambient') ?? true))
        FutureBuilder(
          key: ValueKey((session, book!.id)),
          initialData: switch (session.lastCover(book!.id)?.imageProvider) {
            final MemoryImage source => source,
            _ => null,
          },
          future: session.cover(book!.id),
          builder: (c, s) => s.data == null
              ? const SizedBox.shrink()
              : LayoutBuilder(
                  builder: (_, b) => RepaintBoundary(
                    child: CoverLight.fromImage(
                      ResizeImage(
                        s.data!,
                        width: 120,
                        policy: ResizeImagePolicy.fit,
                      ),
                      b.biggest,
                      dim,
                      immersive: immersive,
                      immediate:
                          Tones.of(context) == Tones.phoneDark &&
                          b.maxHeight > b.maxWidth &&
                          b.maxWidth * b.maxHeight <= 640000,
                      spotlight:
                          !immersive &&
                          dim < .2 &&
                          Tones.of(context) == Tones.phoneDark &&
                          b.maxHeight > b.maxWidth,
                    ),
                  ),
                ),
        ),
      child,
    ],
  );
}
