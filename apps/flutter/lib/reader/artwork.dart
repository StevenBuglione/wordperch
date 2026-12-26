import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../domain/cover_shape.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/book_cloth.dart';
import '../ui/couch/standing.dart';
import '../ui/cover_lift.dart';
import '../ui/cover_light.dart';
import '../ui/ground.dart';
import '../ui/scroll_value.dart';
import 'book_route.dart';
import 'collection_chrome.dart';
import 'cover_slot.dart';
import 'device_style.dart';
import 'front/cover_faces.dart';
import 'library_session.dart';
import 'listening/heard_mark.dart';
import 'page_glow.dart';

Widget linkedJacket(BuildContext context, BookCover cover, {Key? key}) =>
    linkedCover(context, cover.book.id, cover, key: key);

Widget linkedCover(BuildContext context, String id, Widget cover, {Key? key}) {
  if (MediaQuery.disableAnimationsOf(context)) return cover;
  final chrome = context.dependOnInheritedWidgetOfExactType<CollectionChrome>();
  final source = chrome?.jacketSource;
  final route = key == null ? null : ModalRoute.of(context);
  final opening = route is BookRoute ? route : null;
  return Hero(
    key: key ?? chrome?.sourceKey(id),
    tag: source == null ? ('featured', id) : (source, id),
    transitionOnUserGestures: true,
    curve: opening == null ? Curves.fastOutSlowIn : Curves.linear,
    createRectTween:
        opening?.jacket ?? (begin, end) => RectTween(begin: begin, end: end),
    child: cover,
  );
}

class PlainCover extends StatelessWidget {
  const PlainCover(
    this.title,
    this.width, {
    this.author,
    this.cloth,
    super.key,
  });
  final String title;
  final String? author;
  final int? cloth;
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
    if (displayOf(context).mobile || televisionOf(context)) {
      return _BoundCover(title, author, width, cloth);
    }
    final longest = title
        .split(' ')
        .fold<int>(1, (n, word) => word.length > n ? word.length : n);
    final size = (width * 1.6 / longest).clamp(0.0, width * .16);
    return Container(
      padding: EdgeInsets.all(width * .10),
      alignment: Alignment.bottomLeft,
      color: Tones.of(context) == Tones.paper
          ? const Color(0xffe5e1db)
          : const Color(0xff2c2c2e),
      child: text(
        title,
        size,
        book: true,
        lines: 5,
        height: 1.15,
        color: muted,
      ),
    );
  }
}

class _BoundCover extends StatelessWidget {
  const _BoundCover(this.title, this.author, this.width, this.mark);
  final int? mark;
  final String title;
  final String? author;
  final double width;

  TextStyle _lettering(double size, Color color) => type(
    size,
    book: true,
    optical: true,
    weight: FontWeight.w500,
    height: 1.12,
    tracking: -size * .012,
    color: color,
  );

  double _size(BuildContext context) {
    final measure = TextPainter(
      text: TextSpan(text: title, style: _lettering(100, white)),
      textDirection: Directionality.of(context),
    )..layout();
    final widest = measure.minIntrinsicWidth;
    measure.dispose();
    final most = width * (title.length > 34 ? .108 : .145);
    return widest <= 0 ? most : (width * 65 / widest).clamp(width * .07, most);
  }

  @override
  Widget build(BuildContext context) {
    final chosen = mark;
    final cloth = chosen == null ? BookCloth.of(title) : BookCloth.at(chosen);
    final labelled = chosen == null
        ? BookCloth.labelled(title)
        : BookCloth.labelledAt(chosen);
    return MediaQuery.withNoTextScaling(
      child: DecoratedBox(
        decoration: BoxDecoration(gradient: cloth.face),
        child: width < 60
            ? Center(
                child: Text(
                  PlainCover.initial(title),
                  style: _lettering(width * .52, cloth.foil),
                ),
              )
            : labelled
            ? _label(context, cloth)
            : _frame(context, cloth),
      ),
    );
  }

  Widget _name(BuildContext context, Color color) => Text(
    title,
    style: _lettering(_size(context), color),
    textAlign: TextAlign.center,
    maxLines: 6,
    overflow: TextOverflow.ellipsis,
  );

  Widget? _writer(Color color) {
    final name = author?.trim() ?? '';
    if (name.isEmpty || width < 84) return null;
    return Text(
      name,
      style: type(
        (width * .07).clamp(7.5, 17),
        weight: FontWeight.w500,
        height: 1.2,
        tracking: .1,
        color: color,
      ),
      textAlign: TextAlign.center,
      maxLines: 2,
      overflow: TextOverflow.ellipsis,
    );
  }

  double get _hairline => (width * .0055).clamp(.5, 1.4);

  Widget _frame(BuildContext context, BookCloth cloth) {
    final line = cloth.foil.withValues(alpha: .62);
    return Container(
      margin: EdgeInsets.all(width * .062),
      padding: EdgeInsets.fromLTRB(
        width * .055,
        width * .13,
        width * .055,
        width * .08,
      ),
      decoration: BoxDecoration(
        border: Border.all(color: line, width: _hairline),
      ),
      child: Column(
        children: [
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Flexible(child: _name(context, cloth.foil)),
                Container(
                  margin: EdgeInsets.only(top: width * .075),
                  width: width * .16,
                  height: _hairline * 1.4,
                  color: line,
                ),
              ],
            ),
          ),
          ?_writer(cloth.foil.withValues(alpha: .9)),
        ],
      ),
    );
  }

  Widget _label(BuildContext context, BookCloth cloth) {
    final line = cloth.ground.withValues(alpha: .5);
    return Padding(
      padding: EdgeInsets.symmetric(vertical: width * .13),
      child: Column(
        children: [
          Expanded(
            child: Align(
              alignment: Alignment.topCenter,
              child: Container(
                width: double.infinity,
                color: cloth.foil,
                padding: EdgeInsets.symmetric(vertical: width * .035),
                child: Container(
                  constraints: BoxConstraints(minHeight: width * .44),
                  padding: EdgeInsets.symmetric(
                    horizontal: width * .1,
                    vertical: width * .05,
                  ),
                  decoration: BoxDecoration(
                    border: Border.symmetric(
                      horizontal: BorderSide(color: line, width: _hairline),
                    ),
                  ),
                  child: Center(
                    heightFactor: 1,
                    child: _name(context, cloth.ground),
                  ),
                ),
              ),
            ),
          ),
          ?_writer(cloth.foil),
        ],
      ),
    );
  }
}

class _ClothLight extends StatelessWidget {
  const _ClothLight(this.title, this.scroll);
  final String title;
  final ScrollController? scroll;

  @override
  Widget build(BuildContext context) {
    final light = DecoratedBox(
      decoration: BoxDecoration(gradient: BookCloth.of(title).light),
      child: const SizedBox.expand(),
    );
    final moving = scroll;
    if (moving == null) return light;
    return ScrollValue<double>(
      source: moving,
      read: () => moving.positions.length == 1 ? moving.offset : 0,
      child: light,
      builder: (_, y, child) =>
          Transform.translate(offset: Offset(0, -y), child: child),
    );
  }
}

enum CoverCut { framed, whole, seated, standing }

class BookCover extends StatelessWidget {
  const BookCover(
    this.session,
    this.book,
    this.height, {
    this.lifted = false,
    this.marked = true,
    this.dimmed = false,
    this.cut = CoverCut.framed,
    this.most = CoverShape.widest,
    this.alignment = Alignment.center,
    super.key,
  });
  final bool lifted, dimmed, marked;
  final CoverCut cut;
  final Alignment alignment;
  final double most;
  final LibrarySession session;
  final CatalogBook book;
  final double height;

  double get _most => book.recorded ? math.max(most, 1) : most;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final portrait = d.mobile && !d.short;
    if (cut != CoverCut.standing && (!portrait || cut == CoverCut.framed)) {
      return CoverSlot(
        session,
        CoverRef.of(book),
        Size(
          height *
              switch (lifted) {
                true when book.recorded => .68,
                true => .704,
                false => .675,
              },
          height,
        ),
        (context, size) => _bound(context, size, portrait: portrait),
        alignment: alignment,
      );
    }
    return ValueListenableBuilder(
      valueListenable: CoverFaces.of(session).watch(CoverRef.of(book)),
      builder: (context, face, _) => _bound(
        context,
        cut == CoverCut.seated
            ? CoverShape.seated(face?.shape, height, most: _most)
            : CoverShape.whole(face?.shape, height, most: _most),
        portrait: true,
        face: face,
      ),
    );
  }

  Widget _bound(
    BuildContext context,
    Size size, {
    required bool portrait,
    CoverFace? face,
  }) {
    final width = size.width;
    final fallback = PlainCover(book.title, width, author: book.author);
    final fills = CoverShape.fills(face?.shape, size.aspectRatio);
    final radius = BorderRadius.circular(
      lifted ? (height < 300 ? 8 : 11) : height * .037,
    );
    final couch = televisionOf(context);
    return CoverStanding(
      radius: radius.topLeft.x,
      child: ExcludeSemantics(
        child: Container(
          width: width,
          height: size.height,
          clipBehavior: Clip.antiAlias,
          decoration: BoxDecoration(
            color: fills ? glass : face!.tint(context, book.title),
            borderRadius: radius,
            boxShadow: couch
                ? null
                : const [
                    BoxShadow(
                      color: Colors.black45,
                      offset: Offset(0, 12),
                      blurRadius: 22,
                    ),
                  ],
          ),
          foregroundDecoration:
              lifted &&
                  !book.recorded &&
                  width >= 90 &&
                  !AccessScope.opaque(context)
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
              : lifted && book.recorded && !AccessScope.opaque(context)
              ? BoxDecoration(
                  borderRadius: radius,
                  border: Border.all(color: const Color(0x1fffffff)),
                )
              : dimmed
              ? BoxDecoration(
                  color: const Color(0x59000000),
                  borderRadius: radius,
                )
              : null,
          child: HeardMark.over(
            width,
            shown: book.recorded && marked,
            book.drawn && portrait
                ? fallback
                : CoverImage(
                    session,
                    book.id,
                    width: width,
                    height: size.height,
                    fit: fills ? BoxFit.cover : BoxFit.contain,
                    fallback: fallback,
                    reveal: portrait,
                  ),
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
    this.fit = BoxFit.cover,
    this.pending,
    super.key,
  });
  final BoxFit fit;
  final Widget? pending;
  final LibrarySession session;
  final String id;
  final double width;
  final double? height;
  final Widget fallback;
  final bool reveal;

  @override
  Widget build(BuildContext context) {
    final pixels =
        MediaQuery.devicePixelRatioOf(context) * CoverDetail.of(context);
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
        final blank = ColoredBox(color: Tones.of(context).control);
        final pending =
            this.pending ?? (reveal ? SizedBox.expand(child: blank) : fallback);
        if (provider == null) {
          return s.connectionState == ConnectionState.waiting
              ? pending
              : fallback;
        }
        return Image(
          image: provider,
          gaplessPlayback: true,
          filterQuality: FilterQuality.low,
          fit: fit,
          excludeFromSemantics: true,
          frameBuilder: (context, child, frame, sync) {
            if (frame == null) {
              if (!reveal) return child;
              if (previous == null || previous == provider) return pending;
              return Image(
                image: previous,
                fit: fit,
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
                        pending,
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
    this.picked = false,
    this.ceiling,
  });
  final LibrarySession session;
  final CatalogBook? book;
  final Widget child;
  final double dim;
  final double? ceiling;
  final bool immersive, playing, navigation, picked;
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
      if (book case final book?
          when Tones.of(context) == Tones.paper &&
              displayOf(context).mobile &&
              !immersive &&
              dim < .2 &&
              !AccessScope.opaque(context) &&
              (StyleScope.of(context)?.settings.chrome.enabled('ambient') ??
                  true))
        PageGlow(session, book.id, scroll: detailsScroll),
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
              ? s.connectionState == ConnectionState.done &&
                        !immersive &&
                        dim < .2 &&
                        displayOf(context).mobile &&
                        Tones.of(context) == Tones.phoneDark
                    ? _ClothLight(book!.title, detailsScroll)
                    : const SizedBox.shrink()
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
                            picked ||
                                (portrait && mobile && (spotlight || immersive))
                            ? s.data
                            : null,
                        playing: playing,
                        detailsScroll: detailsScroll,
                        immediate: immediate,
                        spotlight: spotlight,
                        ceiling: ceiling,
                        soft: displayOf(context).couch,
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
