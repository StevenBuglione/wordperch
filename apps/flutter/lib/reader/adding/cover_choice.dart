import 'dart:async';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import '../../data/adding/covers.dart';
import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/picker.dart'
    if (dart.library.js_interop) '../../data/web_picker.dart';
import '../../domain/own_cover.dart';
import '../../kit.dart';
import '../../ui/leave_page.dart';
import '../../ui/sendable_picture.dart';
import '../../ui/wp_glyph.dart';
import '../front/cover_faces.dart';
import '../front/parts.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'pieces.dart';
import 'words.dart';

class CoverPicture {
  CoverPicture(this.bytes, this.shape) : image = MemoryImage(bytes);
  final Uint8List bytes;
  final double shape;
  final MemoryImage image;

  static Future<CoverPicture?> read(Uint8List bytes) async {
    ui.ImageDescriptor? seen;
    try {
      seen = await ui.ImageDescriptor.encoded(
        await ui.ImmutableBuffer.fromUint8List(bytes),
      );
      return CoverPicture(bytes, (seen.width / seen.height).clamp(.2, 5));
    } on Object catch (_) {
      return null;
    } finally {
      seen?.dispose();
    }
  }
}

Future<OwnCover?> chooseCover(
  BuildContext context,
  LibrarySession session,
  CoverRef book,
  OwnCover own,
) => smallSheet<OwnCover>(context, CoverChoice(session, book, own));

class CoverChoice extends StatefulWidget {
  const CoverChoice(this.session, this.book, this.own, {super.key});
  final LibrarySession session;
  final CoverRef book;
  final OwnCover own;

  @override
  State<CoverChoice> createState() => _CoverChoiceState();
}

const _height = 153.0, _widest = _height * 2 / 3;

enum _Pick { picture, drawn, back }

typedef _Trial = ({CoverPicture? picture, _Pick way});

class _CoverChoiceState extends State<CoverChoice> {
  late final covers = BookCovers(widget.session.api);
  late final Future<CoverPicture?> before = own.chosen
      ? _before()
      : Future.value();
  _Trial? trial;
  bool busy = false;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);

  OwnCover get own => widget.own;
  CoverRef get book => widget.book;

  Future<CoverPicture?> _before() async {
    if (!own.hasFound) return null;
    try {
      final bytes = await covers.found(book.id);
      return bytes == null ? null : await CoverPicture.read(bytes);
    } on ApiFailure {
      return null;
    }
  }

  Future<void> _pick(Future<Uint8List?> Function() from) async {
    if (busy) return;
    busy = true;
    CoverPicture? picture;
    final wrong = await problemIn(context, () async {
      final chosen = await from();
      if (chosen == null) return;
      final sent = await sendablePicture(chosen);
      picture = sent == null ? null : await CoverPicture.read(sent);
      if (picture == null) throw const ApiFailure(422, 'invalid_cover');
    });
    busy = false;
    if (!mounted) return;
    setState(() {
      problemSaid = wrong;
      if (picture != null) trial = (picture: picture, way: _Pick.picture);
    });
  }

  Future<void> _goBack() async {
    if (busy) return;
    final picture = await before;
    if (mounted) setState(() => trial = (picture: picture, way: _Pick.back));
  }

  void _draw() {
    if (busy) return;
    setState(() => trial = (picture: null, way: _Pick.drawn));
  }

  Future<void> _keep(_Trial tried) async {
    if (busy) return;
    setState(() {
      busy = true;
      problemSaid = null;
    });
    OwnCover? after;
    final wrong = await problemIn(context, () async {
      after = await holdPage(
        context,
        () => switch (tried.way) {
          _Pick.picture => covers.choose(book.id, tried.picture!.bytes),
          _Pick.drawn => covers.chooseDrawn(book.id),
          _Pick.back => covers.takeBack(book.id),
        },
      );
    });
    if (!mounted) return;
    if (wrong != null) {
      return setState(() {
        busy = false;
        problemSaid = (ReaderStrings w) => w.addingNotSaved(wrong(w));
      });
    }
    widget.session.showCover(book.id, tried.picture?.image);
    CoverFaces.of(widget.session).again(book.id);
    leavePage(context, after);
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Semantics(
        header: true,
        child: text(
          context.words.addingCover,
          PhoneText.heading.size,
          weight: FontWeight.w700,
          tracking: -.55,
        ),
      ),
      gap(18),
      ...switch (trial) {
        final tried? => _trying(context, tried),
        null => _choices(context),
      },
    ],
  );

  List<Widget> _trying(BuildContext context, _Trial tried) {
    final words = context.words;
    return [
      Center(child: _face(tried.picture, 236)),
      gap(24),
      if (problem case final said?) ...[
        Center(child: SheetProblem(said, centred: true)),
        gap(14),
      ] else if (own.version != null) ...[
        Center(
          child: text(
            own.yours ? words.libraryOwnPictureGoes : words.addingCoverGoes,
            PhoneText.note.size,
            color: quiet(context),
            align: TextAlign.center,
          ),
        ),
        gap(14),
      ],
      Center(
        child: Wrap(
          alignment: WrapAlignment.center,
          spacing: 8,
          runSpacing: 8,
          children: [
            Pill(
              busy ? words.commonSaving : words.addingCoverKeep,
              () => unawaited(_keep(tried)),
              strong: true,
            ),
            if (!busy)
              Pill(
                tried.way == _Pick.picture
                    ? words.addingCoverAnother
                    : words.commonCancel,
                () => setState(() {
                  trial = null;
                  problemSaid = null;
                }),
              ),
          ],
        ),
      ),
    ];
  }

  Widget _face(CoverPicture? picture, double height, {double? widest}) =>
      picture == null
      ? SeatedCover(
          widget.session,
          CoverRef(
            id: book.id,
            title: book.title,
            author: book.author,
            drawn: true,
          ),
          height,
          widest: widest,
        )
      : SeatedPicture(picture.image, picture.shape, height, widest: widest);

  List<Widget> _choices(BuildContext context) {
    final words = context.words;
    return [
      Wrap(
        spacing: 16,
        runSpacing: 16,
        children: [
          _Tile(
            coverFrom(words, own),
            SeatedCover(widget.session, book, _height, widest: _widest),
            on: true,
          ),
          if (own.chosen)
            FutureBuilder(
              future: before,
              builder: (context, found) =>
                  found.connectionState == ConnectionState.done
                  ? _Tile(
                      coverUnder(words, own),
                      _face(found.data, _height, widest: _widest),
                      take: () => unawaited(_goBack()),
                    )
                  : const SizedBox(width: _widest, height: _height),
            ),
          if (own.hasFound && !own.drawn)
            _Tile(
              words.addingCoverDrawn,
              _face(null, _height, widest: _widest),
              take: _draw,
            ),
        ],
      ),
      gap(22),
      if (problem case final said?) ...[SheetProblem(said), gap(16)],
      _Way(
        Icons.image_outlined,
        words.libraryChoosePicture,
        () => unawaited(_pick(pickPicture)),
      ),
      if (!kIsWeb)
        _Way(
          Icons.article_outlined,
          words.addingCoverFile,
          () => unawaited(_pick(pickPictureFile)),
        ),
      if (own.chosen)
        _Way(Icons.undo, coverBack(words, own), () => unawaited(_goBack())),
    ];
  }
}

class _Tile extends StatelessWidget {
  const _Tile(this.from, this.cover, {this.on = false, this.take});
  final String from;
  final Widget cover;
  final bool on;
  final VoidCallback? take;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final picture = SizedBox(
      height: _height,
      child: Align(
        alignment: AlignmentDirectional.bottomStart,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            cover,
            if (on)
              PositionedDirectional(
                end: -7,
                bottom: -7,
                child: Container(
                  width: 24,
                  height: 24,
                  decoration: BoxDecoration(
                    color: tones.ink,
                    shape: BoxShape.circle,
                    border: Border.all(color: tones.canvas, width: 1.5),
                  ),
                  child: WpGlyph(Icons.check, size: 14, color: tones.canvas),
                ),
              ),
          ],
        ),
      ),
    );
    final label = text(from, PhoneText.note.size, color: quiet(context));
    final face = largeText(context)
        ? Row(
            spacing: 20,
            children: [
              picture,
              Expanded(child: label),
            ],
          )
        : SizedBox(
            width: 110,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [picture, gap(8), label],
            ),
          );
    return switch (take) {
      final run? => Press(from, run, face, radius: 8, grow: false),
      null => Semantics(
        label: from,
        selected: on,
        excludeSemantics: true,
        child: face,
      ),
    };
  }
}

class _Way extends StatelessWidget {
  const _Way(this.icon, this.label, this.run);
  final IconData icon;
  final String label;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => Press(
    label,
    run,
    Container(
      constraints: const BoxConstraints(minHeight: 56),
      padding: const EdgeInsets.symmetric(vertical: 10),
      decoration: BoxDecoration(border: Border(top: hairline(context))),
      child: Row(
        spacing: 13,
        children: [
          WpGlyph(icon, size: 21),
          Expanded(child: text(label, PhoneText.body.size, tracking: -.35)),
          WpGlyph(Icons.chevron_right, size: 15, color: quiet(context)),
        ],
      ),
    ),
    radius: UiCorner.cell,
    grow: false,
  );
}
