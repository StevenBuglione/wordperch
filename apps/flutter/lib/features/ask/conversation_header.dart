import '../../ui/wp_glyph.dart';
import 'source_picker.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/navigation.dart';
import '../../app/destination.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'history.dart';

class ConversationHeader extends StatelessWidget {
  const ConversationHeader(
    this.d,
    this.gutter,
    this.title,
    this.answered,
    this.scope,
    this.models,
    this.newChat,
    this.clear,
    this.back, {
    super.key,
  });
  final Display d;
  final double gutter;
  final String title;
  final bool answered;
  final VoidCallback scope, models, newChat, clear, back;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final data = nav.data;
    final id = data.contextBook;
    final tv = d.couch, compactWeb = d.narrow;
    return Stack(
      fit: StackFit.expand,
      children: [
        if (d.mobile || tv && answered)
          Positioned(
            left: gutter,
            right: gutter,
            top: d.top + 7,
            child: between([
              if (tv)
                Row(
                  children: [
                    action(title, Icons.menu_book_outlined, scope, tv: true),
                    gap(20),
                    action('New chat', Icons.edit_outlined, newChat, tv: true),
                  ],
                )
              else
                circle(
                  answered ? 'Back' : 'History',
                  answered ? Icons.chevron_left : Icons.short_text,
                  answered ? back : () => history(context, d),
                ),
              if (!tv)
                action(data.model, null, models, arrow: true, flat: true),
              if (tv)
                action('Back', Icons.arrow_back, back, tv: true)
              else
                circle('New chat', Icons.edit_outlined, newChat, flat: true),
            ]),
          ),
        if (compactWeb)
          Positioned(
            left: gutter,
            top: d.header,
            child: Row(
              children: [
                if (answered)
                  circle('Back', Icons.chevron_left, back, flat: true),
                circle(
                  'Recent chats',
                  Icons.short_text_rounded,
                  () => history(context, d),
                  flat: true,
                ),
              ],
            ),
          ),
        if (answered && !d.mobile && !tv)
          Positioned(
            left: gutter,
            right: gutter,
            top: d.header + (compactWeb ? 48 : 0),
            child: Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 780),
                child: Row(
                  children: [
                    if (id != null)
                      Press(
                        'Reading context',
                        scope,
                        Row(
                          children: [
                            Jacket(id < 0 ? 0 : id, 28),
                            gap(10),
                            Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                text(title, 16, bold: true),
                                text(
                                  id < 0
                                      ? 'Up to your place in each book'
                                      : limitOf(data, id),
                                  14,
                                  color: muted,
                                ),
                              ],
                            ),
                            const WpGlyph(Icons.expand_more, size: 18),
                          ],
                        ),
                      ),
                    if (id != null)
                      circle('Clear context', Icons.close, clear, flat: true),
                    const Spacer(),
                    circle(
                      'Conversation options',
                      Icons.more_horiz,
                      () => context.read<AppNavigation>().go(
                        Destination.manageChat,
                      ),
                      flat: true,
                    ),
                  ],
                ),
              ),
            ),
          ),
      ],
    );
  }
}
