import 'package:material_ui/material_ui.dart';

import '../../domain/chat_attachment.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

class QuoteBlock extends StatelessWidget {
  const QuoteBlock(
    this.item, {
    required this.width,
    required this.remove,
    super.key,
  });
  final ChatAttachment item;
  final double width;
  final VoidCallback remove;

  static const _lines = 3, _side = 18.0, _close = 44.0;

  static String _words(ChatAttachment item) =>
      (item.body ?? item.title).trim().replaceAll(RegExp(r'\s+'), ' ');

  static TextStyle _style(BuildContext context) => type(
    17,
    book: true,
    height: 1.38,
    color: Tones.of(context).ink.withValues(alpha: .86),
    optical: true,
  );

  static double heightOf(
    BuildContext context,
    ChatAttachment item,
    double width,
  ) {
    final scaler = MediaQuery.textScalerOf(context);
    final painter = TextPainter(
      text: TextSpan(text: _words(item), style: _style(context)),
      textScaler: scaler,
      textDirection: Directionality.of(context),
      maxLines: _lines,
      ellipsis: '…',
    )..layout(maxWidth: width - _side - _close);
    final height = painter.height;
    painter.dispose();
    final source = item.scope == null ? 0.0 : scaler.scale(14) * 1.3 + 3;
    return (14 + height + source + 11).ceilToDouble();
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Container(
      height: heightOf(context, item, width),
      decoration: BoxDecoration(
        border: Border(
          bottom: BorderSide(color: tone.ink.withValues(alpha: .1), width: .7),
        ),
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(
            child: Padding(
              padding: const EdgeInsetsDirectional.only(start: _side, top: 14),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 3,
                children: [
                  Text(
                    _words(item),
                    style: _style(context),
                    maxLines: _lines,
                    overflow: TextOverflow.ellipsis,
                  ),
                  if (item.scope case final scope?)
                    Text(
                      scope,
                      style: type(
                        14,
                        height: 1.3,
                        color: tone.secondary,
                        weight: FontWeight.w500,
                      ),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                ],
              ),
            ),
          ),
          Press(
            context.words.composerRemove(item.title),
            remove,
            SizedBox.square(
              dimension: _close,
              child: Center(
                child: WpGlyph(
                  Icons.close_rounded,
                  size: 14,
                  color: tone.secondary,
                ),
              ),
            ),
            grow: false,
          ),
        ],
      ),
    );
  }
}
