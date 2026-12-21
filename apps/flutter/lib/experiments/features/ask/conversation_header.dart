import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../catalog/jacket.dart';
import 'history.dart';
import 'source_picker.dart';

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
    final tv = d.couch;
    final options = circle(
      'Conversation options',
      Icons.more_horiz,
      () => nav.go(Destination.manageChat),
      flat: true,
    );
    final books = _BookScope(d, scope, clear);
    return Stack(
      fit: StackFit.expand,
      children: [
        if (tv && answered)
          Positioned(
            left: gutter,
            right: gutter,
            top: d.top + 7,
            child: between([
              Row(
                children: [
                  action(title, Icons.menu_book_outlined, scope, tv: true),
                  gap(20),
                  action('New chat', Icons.edit_outlined, newChat, tv: true),
                ],
              ),
              action('Back', Icons.arrow_back, back, tv: true),
            ]),
          ),
        if (d.mobile)
          Positioned(
            left: gutter,
            right: gutter,
            top: d.top + 7,
            child: Column(
              children: [
                Row(
                  children: [
                    circle(
                      answered ? 'Back' : 'History',
                      answered ? Icons.chevron_left : Icons.short_text,
                      answered ? back : () => history(context, d),
                    ),
                    if (d.short && answered && !data.scope.free)
                      Expanded(flex: 3, child: books)
                    else
                      const Spacer(),
                    Flexible(
                      flex: d.short ? 2 : 4,
                      child: action(
                        data.model,
                        null,
                        models,
                        arrow: true,
                        flat: true,
                      ),
                    ),
                    const Spacer(),
                    circle(
                      'New chat',
                      Icons.edit_outlined,
                      newChat,
                      flat: true,
                    ),
                    options,
                  ],
                ),
                if (answered && !d.short && !data.scope.free)
                  Padding(padding: const EdgeInsets.only(top: 7), child: books),
              ],
            ),
          ),
        if (d.narrow)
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
            top: d.header + (d.narrow ? 48 : 0),
            child: Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 716),
                child: SizedBox(
                  height: d.h <= 650 ? 48 : 66,
                  child: Row(
                    children: [
                      Expanded(
                        child: Align(
                          alignment: Alignment.centerLeft,
                          child: books,
                        ),
                      ),
                      options,
                    ],
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}

class _BookScope extends StatelessWidget {
  const _BookScope(this.d, this.choose, this.clear);
  final Display d;
  final VoidCallback choose, clear;
  @override
  Widget build(BuildContext context) {
    final data = context.read<AppNavigation>().data;
    final scope = data.scope;
    final id = scope.book;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Flexible(
          child: Press(
            'Reading context',
            choose,
            Container(
              constraints: const BoxConstraints(minHeight: 46),
              padding: const EdgeInsets.symmetric(horizontal: 9),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: 8,
                children: [
                  if (id != null && id >= 0)
                    Jacket(id, 28)
                  else
                    WpGlyph(
                      scope.library
                          ? Icons.library_books_outlined
                          : Icons.menu_book,
                      size: 17,
                      color: gold,
                    ),
                  Flexible(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        text(
                          scope.free ? 'Choose books' : scope.label,
                          17,
                          lines: 1,
                        ),
                        if (!d.mobile && id != null)
                          text(
                            id < 0
                                ? 'Up to your place in each book'
                                : limitOf(data, id),
                            14,
                            color: muted,
                            lines: 1,
                          ),
                      ],
                    ),
                  ),
                  const WpGlyph(Icons.expand_more, size: 15, color: muted),
                ],
              ),
            ),
          ),
        ),
        if (!scope.free)
          circle('Clear context', Icons.close, clear, flat: true),
      ],
    );
  }
}
