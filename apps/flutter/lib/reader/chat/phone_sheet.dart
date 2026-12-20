import 'package:flutter/material.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

Future<T?> showChatSheet<T>(
  BuildContext context,
  String title,
  Widget Function(ScrollController scroll) content,
) => showModalBottomSheet<T>(
  context: context,
  isScrollControlled: true,
  useSafeArea: true,
  backgroundColor: Colors.transparent,
  elevation: 0,
  showDragHandle: false,
  constraints: const BoxConstraints(maxWidth: 680),
  barrierColor: AccessScope.opaque(context)
      ? Tones.of(context).canvas.withValues(alpha: .94)
      : const Color(0x52000000),
  sheetAnimationStyle: AnimationStyle(
    duration: motion(context, 335),
    reverseDuration: motion(context, 255),
  ),
  builder: (c) => _PhoneSheet(title, content),
);

class _PhoneSheet extends StatelessWidget {
  const _PhoneSheet(this.title, this.content);
  final String title;
  final Widget Function(ScrollController scroll) content;

  @override
  Widget build(BuildContext context) {
    final keyboard = MediaQuery.viewInsetsOf(context).bottom;
    final large =
        MediaQuery.sizeOf(context).height < 540 ||
        MediaQuery.textScalerOf(context).scale(17) > 22;
    final tone = Tones.of(context);
    return Padding(
      padding: EdgeInsets.only(bottom: keyboard),
      child: DraggableScrollableSheet(
        expand: false,
        snap: true,
        snapSizes: large ? null : const [.68],
        minChildSize: large ? .72 : .42,
        initialChildSize: large ? .98 : .68,
        maxChildSize: .98,
        builder: (c, scroll) => Material(
          color: tone.raised,
          borderRadius: const BorderRadius.vertical(top: Radius.circular(32)),
          clipBehavior: Clip.antiAlias,
          child: SafeArea(
            top: false,
            child: LayoutBuilder(
              builder: (c, box) => Column(
                children: [
                  Container(
                    height: 4,
                    width: 34,
                    margin: const EdgeInsets.only(top: 7, bottom: 3),
                    decoration: pane(
                      radius: 2,
                      fill: tone.ink.withValues(alpha: .27),
                    ),
                  ),
                  if (box.maxHeight > 210)
                    Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 14),
                      child: Row(
                        children: [
                          const SizedBox(width: 44),
                          Expanded(
                            child: Semantics(
                              header: true,
                              child: text(
                                title,
                                18,
                                bold: true,
                                lines: 1,
                                align: TextAlign.center,
                              ),
                            ),
                          ),
                          IconButton(
                            tooltip: context.words.commonClose,
                            style: IconButton.styleFrom(
                              backgroundColor: tone.control,
                            ),
                            onPressed: () => Navigator.pop(context),
                            icon: const WpGlyph(Icons.close, size: 20),
                          ),
                        ],
                      ),
                    ),
                  Expanded(child: content(scroll)),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
