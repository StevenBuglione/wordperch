import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/shown_picture.dart';
import 'i18n/language.dart';

class ChapterPicture extends StatefulWidget {
  const ChapterPicture(
    this.load,
    this.label, {
    super.key,
    required this.ink,
    this.alone = false,
  });
  static const mostEnlarged = 2.0;
  final Future<Uint8List> Function() load;
  final String label;
  final Color ink;
  final bool alone;
  @override
  State<ChapterPicture> createState() => _ChapterPictureState();
}

class _ChapterPictureState extends State<ChapterPicture> {
  late final Future<Uint8List> _bytes = widget.load();

  String _named(BuildContext context) =>
      widget.label.trim().isEmpty ? context.words.readerPicture : widget.label;

  Widget _missing(BuildContext context) => Center(
    child: text(
      _named(context),
      17,
      color: widget.ink.withValues(alpha: .7),
      align: TextAlign.center,
    ),
  );

  @override
  Widget build(BuildContext context) => FutureBuilder<Uint8List>(
    future: _bytes,
    builder: (context, loaded) {
      if (loaded.hasError) return _missing(context);
      final bytes = loaded.data;
      if (bytes == null) {
        return const Center(child: CircularProgressIndicator.adaptive());
      }
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 6),
        child: LayoutBuilder(
          builder: (context, room) {
            final density = MediaQuery.devicePixelRatioOf(context);
            return Image(
              image: shownPicture(
                bytes,
                room.biggest * density,
                scale: widget.alone ? density / ChapterPicture.mostEnlarged : 1,
              ),
              width: room.maxWidth,
              height: room.maxHeight,
              fit: widget.alone ? BoxFit.scaleDown : BoxFit.contain,
              gaplessPlayback: true,
              semanticLabel: _named(context),
              errorBuilder: (context, _, _) => _missing(context),
            );
          },
        ),
      );
    },
  );
}
