import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../../ui/book_cloth.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/couch/tile_ground.dart';
import '../../library_session.dart';
import '../cover_faces.dart';
import '../seated_cover.dart';

class BookTile extends StatelessWidget {
  const BookTile(this.session, this.book, {this.note, super.key});
  final LibrarySession session;
  final CatalogBook book;
  final String? note;

  static const side = 220.0, space = 34.0;
  static const _title = 25.0, _note = 21.0, _under = 14.0;

  static double height(BuildContext context) {
    final scale = MediaQuery.textScalerOf(context);
    return side + _under + (scale.scale(_title) + scale.scale(_note)) * 1.26;
  }

  @override
  Widget build(BuildContext context) {
    final up = Standing.of(context);
    final ink = Tones.of(context).ink;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        TileLift(
          radius: 18,
          child: SizedBox.square(
            dimension: side,
            child: BookFace(session, CoverRef.of(book), side * .86),
          ),
        ),
        AnimatedPadding(
          duration: motion(context, CouchLook.change.inMilliseconds),
          curve: Curves.easeOutCubic,
          padding: EdgeInsets.only(top: up ? _under + 9 : _under),
          child: SizedBox(
            width: side,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(
                  book.title,
                  _title,
                  weight: FontWeight.w600,
                  tracking: -.3,
                  lines: 1,
                ),
                if (note ?? book.author case final line?)
                  text(
                    line,
                    _note,
                    tracking: -.1,
                    lines: 1,
                    color: ink.withValues(alpha: up ? .86 : .66),
                  ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

class BookCard extends StatelessWidget {
  const BookCard(this.session, this.book, this.why, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final String why;

  static const width = 410.0, space = 30.0;
  static const _least = 545.0, _cover = 346.0, _above = 30.0;
  static const _why = 23.0, _title = 30.0, _author = 26.0;

  static double height(BuildContext context) {
    final scale = MediaQuery.textScalerOf(context);
    final words =
        scale.scale(_why) * 1.26 +
        scale.scale(_title) * 1.16 * 2 +
        scale.scale(_author) * 1.26;
    return math.max(_least, _above + _cover + words + 40);
  }

  @override
  Widget build(BuildContext context) => TileLift(
    radius: 22,
    child: SizedBox(
      width: width,
      height: height(context),
      child: Stack(
        fit: StackFit.expand,
        children: [
          BookFace(
            session,
            CoverRef.of(book),
            _cover,
            widest: width * .8,
            above: _above,
            worded: true,
          ),
          Positioned(
            left: 26,
            right: 22,
            bottom: 22,
            child: ToneScope(
              Tones.couch,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  _line(why, _why, FontWeight.w500, .86),
                  text(
                    book.title,
                    _title,
                    weight: FontWeight.w700,
                    tracking: -.4,
                    height: 1.16,
                    lines: 2,
                    color: Colors.white,
                  ),
                  if (book.author case final author?)
                    _line(author, _author, FontWeight.w400, .92),
                ],
              ),
            ),
          ),
        ],
      ),
    ),
  );

  static Widget _line(
    String said,
    double size,
    FontWeight weight,
    double ink,
  ) => text(
    said,
    size,
    weight: weight,
    tracking: -.2,
    lines: 1,
    color: Colors.white.withValues(alpha: ink),
  );
}

class TileLift extends StatelessWidget {
  const TileLift({required this.radius, required this.child, super.key});
  final double radius;
  final Widget child;

  @override
  Widget build(BuildContext context) => Lifted(
    by: 1.07,
    tilt: .5,
    shine: false,
    radius: radius,
    child: ClipRRect(
      borderRadius: BorderRadius.circular(radius),
      child: Standing(false, child: child),
    ),
  );
}

class BookFace extends StatelessWidget {
  const BookFace(
    this.session,
    this.book,
    this.tall, {
    this.widest,
    this.above,
    this.worded = false,
    super.key,
  });
  final LibrarySession session;
  final CoverRef book;
  final double tall;
  final double? widest, above;
  final bool worded;

  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
      TileColor(session, book, worded: worded),
      Padding(
        padding: EdgeInsets.only(top: above ?? 0),
        child: Align(
          alignment: above == null ? Alignment.center : Alignment.topCenter,
          child: SizedBox(
            height: tall,
            child: Center(
              child: DecoratedBox(
                decoration: BoxDecoration(
                  boxShadow: [
                    BoxShadow(
                      color: const Color(0x80000000),
                      blurRadius: tall * .11,
                      offset: Offset(0, tall * .045),
                    ),
                  ],
                ),
                child: SeatedCover(session, book, tall, widest: widest ?? tall),
              ),
            ),
          ),
        ),
      ),
    ],
  );
}

class TileColor extends StatelessWidget {
  const TileColor(this.session, this.book, {this.worded = false, super.key});
  final LibrarySession session;
  final CoverRef book;
  final bool worded;

  @override
  Widget build(BuildContext context) {
    final cloth = BookCloth.of(book.title).ground;
    if (book.drawn) return TileFace(cloth: cloth, worded: worded);
    final ground = _TileGrounds.of(session).watch(book.id);
    final face = CoverFaces.of(session).watch(book);
    return ListenableBuilder(
      listenable: Listenable.merge([ground, face]),
      builder: (context, _) => TileFace(
        cloth: face.value?.missing ?? false ? cloth : Tones.of(context).control,
        ground: ground.value,
        worded: worded,
      ),
    );
  }
}

class _TileGrounds {
  _TileGrounds._(this._session);
  factory _TileGrounds.of(LibrarySession session) =>
      _all[session] ??= _TileGrounds._(session);

  static final _all = Expando<_TileGrounds>();
  static const _most = 900;
  final LibrarySession _session;
  final _known = <String, ValueNotifier<TileGround?>>{};

  ValueListenable<TileGround?> watch(String id) {
    final found = _known.remove(id);
    if (found != null) return _known[id] = found;
    if (_known.length >= _most) _known.remove(_known.keys.first);
    final ground = _known[id] = ValueNotifier(null);
    unawaited(_paint(id, ground));
    return ground;
  }

  Future<void> _paint(String id, ValueNotifier<TileGround?> ground) async {
    final cover = await _session.cover(id);
    if (cover == null) return;
    final stream = ResizeImage(
      cover,
      width: 96,
      policy: ResizeImagePolicy.fit,
    ).resolve(ImageConfiguration.empty);
    late final ImageStreamListener listener;
    listener = ImageStreamListener((info, _) async {
      stream.removeListener(listener);
      ground.value = await TileGround.draw(info.image);
      info.dispose();
    }, onError: (_, _) => stream.removeListener(listener));
    stream.addListener(listener);
  }
}
