import 'dart:async';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../data/music_shelf.dart';
import '../../kit.dart';
import '../../ui/cover_colors.dart';
import '../artwork.dart';
import 'desk.dart';

class MusicCover extends StatefulWidget {
  const MusicCover(
    this.desk,
    this.source,
    this.item,
    this.title,
    this.side, {
    this.lifted = false,
    this.colored,
    super.key,
  });
  MusicCover.of(
    MusicDesk desk,
    MusicChoice choice,
    double side, {
    bool lifted = false,
    Key? key,
  }) : this(
         desk,
         choice.source!,
         choice.item!,
         choice.title ?? '',
         side,
         lifted: lifted,
         key: key,
       );
  final MusicDesk desk;
  final String source, item, title;
  final double side;
  final bool lifted;
  final ValueChanged<Color>? colored;

  @override
  State<MusicCover> createState() => _MusicCoverState();
}

class _MusicCoverState extends State<MusicCover> {
  static const _sizes = [160, 320, 640];
  Uint8List? picture;
  bool found = false;
  (String, String, int)? asked;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    unawaited(_look());
  }

  @override
  void didUpdateWidget(MusicCover old) {
    super.didUpdateWidget(old);
    unawaited(_look());
  }

  Future<void> _look() async {
    final wide = widget.side * MediaQuery.devicePixelRatioOf(context);
    final size = _sizes.firstWhere((s) => s >= wide, orElse: () => _sizes.last);
    final next = (widget.source, widget.item, size);
    if (asked == next) return;
    asked = next;
    if (widget.desk.source(widget.source)?.can.artwork != true) {
      picture = null;
      found = true;
      return;
    }
    final bytes = await widget.desk.shelf.cover(
      widget.source,
      widget.item,
      size,
    );
    if (!mounted || asked != next) return;
    setState(() {
      picture = bytes;
      found = true;
    });
    if (bytes != null && widget.colored != null) await _color(bytes);
  }

  Future<void> _color(Uint8List bytes) async {
    try {
      final codec = await ui.instantiateImageCodec(bytes, targetWidth: 48);
      final image = (await codec.getNextFrame()).image;
      final colors = await CoverColors.resolve(bytes, image);
      image.dispose();
      codec.dispose();
      if (mounted && colors != null) {
        widget.colored?.call(colors.primary.toColor());
      }
    } on Exception catch (_) {}
  }

  @override
  Widget build(BuildContext context) {
    final side = widget.side, bytes = picture;
    final radius = BorderRadius.circular((side * .09).clamp(6.0, 14.0));
    final plain = PlainCover(widget.title, side);
    return ExcludeSemantics(
      child: Container(
        width: side,
        height: side,
        clipBehavior: Clip.antiAlias,
        decoration: BoxDecoration(
          borderRadius: radius,
          boxShadow: [
            if (widget.lifted)
              const BoxShadow(
                color: Color(0x59000000),
                blurRadius: 26,
                offset: Offset(0, 12),
              ),
          ],
        ),
        foregroundDecoration: BoxDecoration(
          borderRadius: radius,
          border: Border.all(
            color: Tones.of(context).ink.withValues(alpha: .1),
            width: .6,
          ),
        ),
        child: bytes == null
            ? found
                  ? plain
                  : ColoredBox(color: Tones.of(context).control)
            : Image.memory(
                bytes,
                fit: BoxFit.cover,
                gaplessPlayback: true,
                errorBuilder: (_, _, _) => plain,
              ),
      ),
    );
  }
}

class PlaylistCover extends StatefulWidget {
  const PlaylistCover(
    this.desk,
    this.source,
    this.item,
    this.side, {
    super.key,
  });
  final MusicDesk desk;
  final String source;
  final MusicItem item;
  final double side;

  @override
  State<PlaylistCover> createState() => _PlaylistCoverState();
}

class _PlaylistCoverState extends State<PlaylistCover> {
  late final second = widget.desk.shelf.behind(widget.source, widget.item.id);

  @override
  Widget build(BuildContext context) => FutureBuilder<MusicItem?>(
    future: second,
    builder: (context, found) {
      final side = widget.side, back = found.data;
      MusicCover cover(MusicItem item, double side) =>
          MusicCover(widget.desk, widget.source, item.id, item.title, side);
      return SizedBox.square(
        dimension: side,
        child: back == null
            ? cover(widget.item, side)
            : Stack(
                children: [
                  PositionedDirectional(
                    end: 0,
                    top: 0,
                    child: Opacity(opacity: .6, child: cover(back, side * .74)),
                  ),
                  PositionedDirectional(
                    start: 0,
                    bottom: 0,
                    child: cover(widget.item, side * .82),
                  ),
                ],
              ),
      );
    },
  );
}
