import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/cloth_run.dart';
import '../../domain/cover_check.dart';
import '../../domain/cover_title.dart';
import '../../domain/cover_twins.dart';
import '../../kit.dart';
import '../../reader/artwork.dart';
import '../../ui/book_cloth.dart';
import '../../ui/cover_colors.dart';
import 'books.dart';
import 'groups.dart';
import 'poor_jackets.dart';

enum CoverChoice { original, designed }

class JacketFace {
  const JacketFace(
    this.image,
    this.colors,
    this.check, {
    this.shared = false,
    this.cloth,
    this.chosen,
  });
  final CoverChoice? chosen;
  final int? cloth;
  final ui.Image? image;
  final CoverColors? colors;
  final CoverCheck? check;
  final bool shared;

  bool get _poor =>
      shared ||
      switch (check?.verdict) {
        CoverVerdict.blank || CoverVerdict.printedPage || null => true,
        CoverVerdict.cover || CoverVerdict.plain => false,
      };

  bool get redrawn =>
      image == null ||
      switch (chosen) {
        CoverChoice.original => false,
        CoverChoice.designed => true,
        null => _poor,
      };

  CoverChoice? get other {
    if (image == null || check?.verdict == CoverVerdict.blank) return null;
    if (redrawn) return CoverChoice.original;
    final doubtful = _poor || check?.verdict == CoverVerdict.plain;
    return doubtful ? CoverChoice.designed : null;
  }

  JacketFace choosing(CoverChoice? choice) => JacketFace(
    image,
    colors,
    check,
    shared: shared,
    cloth: cloth,
    chosen: choice,
  );
  double get shape =>
      redrawn ? 2 / 3 : (image!.width / image!.height).clamp(.5, 1.6);
}

class Jackets extends ChangeNotifier {
  Jackets._(this._faces);
  final Map<FrontBook, JacketFace> _faces;
  JacketFace of(FrontBook book) =>
      _faces[book] ?? const JacketFace(null, null, null);

  void choose(FrontBook book, CoverChoice choice) {
    _faces[book] = of(book).choosing(choice);
    notifyListeners();
  }

  Future<void> put(FrontBook book, ui.Image image) async {
    _faces[book] = JacketFace(
      image,
      await CoverColors.resolve(image, image),
      null,
      chosen: CoverChoice.original,
    );
    notifyListeners();
  }

  void bind(FrontBook book, int cloth) {
    _faces[book] = JacketFace(null, null, null, cloth: cloth);
    notifyListeners();
  }

  static Future<Jackets> load() async {
    final sheets = <String, ui.Image>{};
    Future<ui.Image> asset(String path) async =>
        sheets[path] ??= await () async {
          final data = await rootBundle.load(path);
          final codec = await ui.instantiateImageCodec(
            data.buffer.asUint8List(),
          );
          return (await codec.getNextFrame()).image;
        }();
    final faces = <FrontBook, JacketFace>{};
    final owners = <FrontBook, CoverOwner>{};
    for (final book in {...frontBooks, ...groupBooks, ...borrowers}) {
      final image = await _picture(book, asset);
      if (image == null) {
        faces[book] = const JacketFace(null, null, null);
        continue;
      }
      final pixels = await _small(image);
      faces[book] = JacketFace(
        image,
        await CoverColors.resolve(image, image),
        CoverCheck.read(pixels, 192),
      );
      owners[book] = (
        print: CoverPrint.read(pixels, 192),
        author: book.author,
        series: null,
      );
    }
    final books = owners.keys.toList();
    for (final i in borrowedCovers(owners.values.toList())) {
      final face = faces[books[i]]!;
      faces[books[i]] = JacketFace(
        face.image,
        face.colors,
        face.check,
        shared: true,
      );
    }
    final drawnTitles = [
      for (final MapEntry(:key, :value) in faces.entries)
        if (value.redrawn) key,
    ];
    List<int> along(String Function(FrontBook book) name) => [
      for (var i = 0; i < drawnTitles.length; i++) i,
    ]..sort((a, b) => name(drawnTitles[a]).compareTo(name(drawnTitles[b])));
    final cloths = clothRun(
      [for (final book in drawnTitles) coverTitle(book.title)],
      BookCloth.kin,
      [along((b) => '${b.author} ${b.title}'), along((b) => b.title)],
    );
    for (final (i, book) in drawnTitles.indexed) {
      final face = faces[book]!;
      faces[book] = JacketFace(
        face.image,
        face.colors,
        face.check,
        shared: face.shared,
        cloth: cloths[i],
      );
    }
    return Jackets._(faces);
  }

  static Future<ui.Image?> _picture(
    FrontBook book,
    Future<ui.Image> Function(String path) asset,
  ) async {
    final poor = PoorJacket.of(book);
    if (poor != null) return drawn(const Size(420, 630), poor.paint);
    final art = book.art;
    if (art == null) return null;
    final [path, ...slot] = art.split('#');
    final source = await asset(path);
    final whole = Offset.zero & Size(source.width + 0.0, source.height + 0.0);
    final from = slot.isEmpty
        ? whole
        : Rect.fromLTWH(
            int.parse(slot.first) % 3 * whole.width / 3,
            int.parse(slot.first) ~/ 3 * whole.height / 2,
            whole.width / 3,
            whole.height / 2,
          ).deflate(3);
    final part = switch (book.jacket) {
      Jacket.square => Rect.fromLTWH(
        from.left,
        from.top,
        from.width,
        from.width,
      ),
      Jacket.wide => Rect.fromLTWH(
        from.left,
        from.bottom - from.width * .7,
        from.width,
        from.width * .7,
      ),
      Jacket.tall => Rect.fromLTWH(
        from.left + from.width * .18,
        from.top + from.height * .14,
        from.width * .62,
        from.height * .86,
      ),
      _ => from,
    };
    return drawn(
      part.size,
      (canvas, size) => canvas.drawImageRect(
        source,
        part,
        Offset.zero & size,
        Paint()..filterQuality = FilterQuality.high,
      ),
    );
  }

  static Future<ui.Image> drawn(
    Size size,
    void Function(Canvas canvas, Size size) paint,
  ) async {
    final record = ui.PictureRecorder();
    paint(Canvas(record), size);
    final picture = record.endRecording();
    final image = await picture.toImage(
      size.width.round(),
      size.height.round(),
    );
    picture.dispose();
    return image;
  }

  static Future<ByteData> _small(ui.Image image) async {
    final small = await drawn(
      const Size(192, 288),
      (canvas, size) => canvas.drawImageRect(
        image,
        Offset.zero & Size(image.width + 0.0, image.height + 0.0),
        Offset.zero & size,
        Paint()..filterQuality = FilterQuality.medium,
      ),
    );
    final pixels = await small.toByteData(
      format: ui.ImageByteFormat.rawStraightRgba,
    );
    small.dispose();
    return pixels!;
  }
}

class JacketScope extends InheritedNotifier<Jackets> {
  const JacketScope(Jackets jackets, {required super.child, super.key})
    : super(notifier: jackets);

  static Jackets of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<JacketScope>()!.notifier!;

  static JacketFace face(BuildContext context, FrontBook book) =>
      of(context).of(book);

  static Color tint(BuildContext context, FrontBook book) {
    final paper = Tones.of(context) == Tones.paper;
    final mine = face(context, book);
    final hue = switch (mine.cloth) {
      final mark? => HSLColor.fromColor(BookCloth.at(mark).ground),
      null => mine.colors?.primary,
    };
    final base = hue ?? const HSLColor.fromAHSL(1, 32, .2, .5);
    final canvas = Tones.of(context).canvas;
    return paper
        ? Color.lerp(
            canvas,
            base
                .withSaturation(math.min(base.saturation, .4))
                .withLightness(.78)
                .toColor(),
            .46,
          )!
        : base
              .withSaturation(math.min(base.saturation, .46))
              .withLightness(.2)
              .toColor();
  }
}

class SeatedCover extends StatelessWidget {
  const SeatedCover(this.book, this.height, {this.widest, super.key});
  final FrontBook book;
  final double height;
  final double? widest;

  static Size measure(JacketFace face, double height, double? widest) {
    final most = widest ?? height * .84;
    final width = math.min(height * face.shape, most);
    return Size(width, width / face.shape);
  }

  @override
  Widget build(BuildContext context) {
    final face = JacketScope.face(context, book);
    final size = measure(face, height, widest);
    final radius = BorderRadius.circular(
      (size.shortestSide * .035).clamp(2, 8),
    );
    final paper = Tones.of(context) == Tones.paper;
    return Container(
      width: size.width,
      height: size.height,
      decoration: BoxDecoration(
        borderRadius: radius,
        boxShadow: [
          BoxShadow(
            color: Color(paper ? 0x33000000 : 0x73000000),
            offset: Offset(0, height * .035),
            blurRadius: height * .085,
          ),
          BoxShadow(
            color: Color(paper ? 0x24000000 : 0x40000000),
            offset: const Offset(0, 1),
            blurRadius: 2,
          ),
        ],
      ),
      foregroundDecoration: BoxDecoration(
        borderRadius: radius,
        border: Border.all(
          width: .5,
          color: Color(paper ? 0x26000000 : 0x2effffff),
        ),
      ),
      child: ClipRRect(
        borderRadius: radius,
        child: face.redrawn
            ? PlainCover(
                coverTitle(book.title),
                size.width,
                author: book.author,
                cloth: face.cloth,
              )
            : RawImage(image: face.image, fit: BoxFit.fill),
      ),
    );
  }
}

class FlyingCover extends StatelessWidget {
  const FlyingCover(this.book, this.height, {this.tag, super.key});
  final FrontBook book;
  final double height;
  final Object? tag;

  @override
  Widget build(BuildContext context) {
    final cover = SeatedCover(book, height);
    final name = tag;
    if (name == null) return cover;
    return Hero(
      tag: name,
      createRectTween: (begin, end) => RectTween(begin: begin, end: end),
      flightShuttleBuilder: (_, _, _, _, _) =>
          FittedBox(child: SeatedCover(book, 178)),
      child: cover,
    );
  }
}

class CoverPile extends StatelessWidget {
  const CoverPile(
    this.books,
    this.height, {
    this.step = 9,
    this.flight,
    super.key,
  });
  final String? flight;
  final List<FrontBook> books;
  final double height, step;

  @override
  Widget build(BuildContext context) {
    final shown = books.take(3).toList();
    final front = SeatedCover.measure(
      JacketScope.face(context, shown.first),
      height,
      null,
    );
    return SizedBox(
      width: front.width + step * (shown.length - 1),
      height: height,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          for (final (i, book) in shown.indexed.toList().reversed)
            PositionedDirectional(
              start: i == 0 ? 0 : null,
              end: i == 0 ? null : step * (shown.length - 1 - i),
              bottom: 0,
              child: FlyingCover(
                book,
                height * (1 - i * .09),
                tag: flight == null ? null : (flight, i),
              ),
            ),
        ],
      ),
    );
  }
}
