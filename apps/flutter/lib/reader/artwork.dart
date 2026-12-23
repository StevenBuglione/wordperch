import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/cover_light.dart';
import '../ui/ground.dart';
import 'book_route.dart';
import 'collection_chrome.dart';
import 'device_style.dart';
import 'library_session.dart';

Widget linkedJacket(BuildContext context, BookCover cover, {Key? key}) {
  if (MediaQuery.disableAnimationsOf(context)) return cover;
  final chrome = context.dependOnInheritedWidgetOfExactType<CollectionChrome>();
  final source = chrome?.jacketSource;
  final route = key == null ? null : ModalRoute.of(context);
  final opening = route is BookRoute ? route : null;
  return Hero(
    key: key ?? chrome?.sourceKey(cover.book.id),
    tag: source == null ? ('featured', cover.book.id) : (source, cover.book.id),
    transitionOnUserGestures: true,
    curve: opening == null ? Curves.fastOutSlowIn : Curves.linear,
    createRectTween:
        opening?.jacket ?? (begin, end) => RectTween(begin: begin, end: end),
    child: cover,
  );
}

class PlainCover extends StatelessWidget {
  const PlainCover(this.title, this.width, {super.key});
  final String title;
  final double width;

  static String initial(String title) {
    const skipped = {'the', 'a', 'an'};
    final words = title.split(' ').where((word) => word.isNotEmpty);
    final word =
        words.where((w) => !skipped.contains(w.toLowerCase())).firstOrNull ??
        words.firstOrNull;
    return word == null ? '' : word.characters.first.toUpperCase();
  }

  @override
  Widget build(BuildContext context) {
    final longest = title
        .split(' ')
        .fold<int>(1, (n, word) => word.length > n ? word.length : n);
    final size = (width * 1.6 / longest).clamp(0.0, width * .16);
    final d = displayOf(context);
    final portrait = d.mobile && !d.short;
    final small = portrait && width < 60;
    final tone = Tones.of(context);
    final words = text(
      small ? initial(title) : title,
      small ? width * .5 : size,
      book: true,
      lines: 5,
      height: 1.15,
      color: portrait ? tone.ink : muted,
    );
    return Container(
      padding: EdgeInsets.all(width * .10),
      alignment: small ? Alignment.center : Alignment.bottomLeft,
      decoration: BoxDecoration(
        color: tone == Tones.paper
            ? const Color(0xffe5e1db)
            : const Color(0xff2c2c2e),
        gradient: portrait && tone == Tones.phoneDark
            ? const LinearGradient(
                begin: Alignment.topLeft,
                end: Alignment.bottomRight,
                colors: [Color(0xff313943), Color(0xff15191f)],
              )
            : null,
      ),
      child: d.mobile ? MediaQuery.withNoTextScaling(child: words) : words,
    );
  }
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
    final d = displayOf(context);
    final portrait = d.mobile && !d.short;
    final fallback = PlainCover(book.title, width);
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
            reveal: portrait,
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
    this.reveal = false,
    super.key,
  });
  final LibrarySession session;
  final String id;
  final double width;
  final double? height;
  final Widget fallback;
  final bool reveal;

  @override
  Widget build(BuildContext context) {
    final pixels = MediaQuery.devicePixelRatioOf(context);
    return FutureBuilder(
      key: ValueKey((session, id)),
      future: session.cover(id),
      builder: (c, s) {
        final previous = session.lastCover(id);
        final provider = s.data == null
            ? (s.connectionState == ConnectionState.waiting ? previous : null)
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
          frameBuilder: (context, child, frame, sync) {
            if (frame == null) {
              if (!reveal) return child;
              if (previous == null || previous == provider) return fallback;
              return Image(
                image: previous,
                fit: BoxFit.cover,
                excludeFromSemantics: true,
                errorBuilder: (_, _, _) => fallback,
              );
            }
            session.rememberCover(id, provider);
            final shown = Grounded(
              PictureGround(
                provider,
                provider.imageProvider,
                Size(width, height ?? width / .675),
              ),
              child: child,
            );
            if (!reveal ||
                sync ||
                previous != null ||
                MediaQuery.disableAnimationsOf(context)) {
              return shown;
            }
            return TweenAnimationBuilder<double>(
              duration: const Duration(milliseconds: 210),
              tween: Tween(begin: 0, end: 1),
              curve: Curves.easeOut,
              child: shown,
              builder: (_, opacity, image) => opacity == 1
                  ? image!
                  : Stack(
                      fit: StackFit.expand,
                      children: [
                        fallback,
                        Opacity(opacity: opacity, child: image),
                      ],
                    ),
            );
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
    this.playing = false,
    this.detailsScroll,
    this.navigation = false,
  });
  final LibrarySession session;
  final CatalogBook? book;
  final Widget child;
  final double dim;
  final bool immersive, playing, navigation;
  final ScrollController? detailsScroll;
  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
      ToneGround(
        navigation
            ? Tones.of(context).navigationCanvas
            : Tones.of(context).canvas,
      ),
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
                  builder: (_, b) {
                    final mobile = displayOf(context).mobile;
                    final portrait =
                        b.maxHeight > b.maxWidth &&
                        (Tones.of(context) == Tones.phoneDark ||
                            (immersive &&
                                mobile &&
                                !MediaQuery.highContrastOf(context)));
                    final immediate =
                        portrait && b.maxWidth * b.maxHeight <= 640000;
                    final spotlight = portrait && !immersive && dim < .2;
                    final cached = immediate && spotlight
                        ? session.lastCover(book!.id)
                        : null;
                    final image =
                        cached != null && cached.imageProvider == s.data
                        ? cached
                        : ResizeImage(
                            s.data!,
                            width: 120,
                            policy: ResizeImagePolicy.fit,
                          );
                    return RepaintBoundary(
                      child: CoverLight.fromImage(
                        image,
                        b.biggest,
                        dim,
                        immersive: immersive,
                        colorSource:
                            portrait && mobile && (spotlight || immersive)
                            ? s.data
                            : null,
                        playing: playing,
                        detailsScroll: detailsScroll,
                        immediate: immediate,
                        spotlight: spotlight,
                        ground: navigation && mobile
                            ? Tones.of(context).navigationCanvas
                            : base,
                      ),
                    );
                  },
                ),
        ),
      child,
    ],
  );
}
