import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/chat_history.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'chat_words.dart';

class ChatRow extends StatelessWidget {
  const ChatRow(
    this.thread,
    this.task,
    this.now, {
    required this.open,
    required this.menu,
    super.key,
  });
  final ChatSummary thread;
  final Json? task;
  final int now;
  final VoidCallback open;
  final ValueChanged<BuildContext> menu;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), tv = d.couch;
    final phone = d.mobile && !d.short;
    final book = thread.book;
    final line = thread.line(context.words, task, now);
    return Row(
      children: [
        Expanded(
          child: Press(
            '${thread.title}, $line${book == null ? '' : ', $book'}',
            open,
            Padding(
              padding: EdgeInsets.symmetric(
                horizontal: tv
                    ? 28
                    : phone
                    ? 4
                    : 12,
                vertical: tv ? 20 : 12,
              ),
              child: Row(
                spacing: tv ? 20 : 12,
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: 3,
                      children: [
                        Row(
                          spacing: 8,
                          children: [
                            if (thread.live != null)
                              SizedBox.square(
                                dimension: tv ? 22 : 14,
                                child: const CircularProgressIndicator(
                                  strokeWidth: 2,
                                ),
                              ),
                            Expanded(
                              child: text(
                                thread.title,
                                tv ? 30 : 17,
                                bold: true,
                                lines: 1,
                              ),
                            ),
                          ],
                        ),
                        if (!phone ||
                            thread.live != null ||
                            thread.preview != null ||
                            thread.mode != 'ask')
                          text(
                            line,
                            tv ? 24 : 14,
                            color: task?['status'] == 'queued' ? gold : muted,
                            lines: 1,
                            phone: PhoneText.note,
                          ),
                        if (d.mobile && book != null)
                          text(book, phone ? 15 : 13, color: muted, lines: 1),
                      ],
                    ),
                  ),
                  if (!d.mobile && book != null)
                    ConstrainedBox(
                      constraints: BoxConstraints(maxWidth: tv ? 360 : 200),
                      child: text(book, tv ? 24 : 13, color: muted, lines: 1),
                    ),
                ],
              ),
            ),
            radius: tv ? 24 : 14,
          ),
        ),
        if (!tv)
          Builder(
            builder: (anchor) => circle(
              context.words.aiChatMore(thread.title),
              Icons.more_horiz,
              () => menu(anchor),
              flat: true,
              menu: true,
            ),
          ),
      ],
    );
  }
}

enum ThreadAction { pin, delete }

Future<ThreadAction?> chatOptions(BuildContext context, ChatSummary t) {
  if (displayOf(context).readerChrome) {
    final w = context.words;
    return showGlassMenu<ThreadAction>(
      context,
      dismiss: w.commonClose,
      width: 238,
      items: [
        GlassMenuItem(
          ThreadAction.pin,
          t.pinned ? w.aiUnpin : w.aiPin,
          t.pinned ? Icons.push_pin : Icons.push_pin_outlined,
        ),
        null,
        GlassMenuItem(
          ThreadAction.delete,
          w.aiDeleteChat,
          Icons.delete_outline,
          destructive: true,
        ),
      ],
    );
  }
  return showPanel<ThreadAction>(
    context,
    Builder(
      builder: (context) => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Semantics(
            header: true,
            child: text(
              t.title,
              19,
              bold: true,
              lines: 2,
              phone: PhoneText.body,
            ),
          ),
          gap(12),
          ListTile(
            leading: const WpGlyph(Icons.push_pin_outlined),
            title: Text(t.pinned ? context.words.aiUnpin : context.words.aiPin),
            onTap: () => Navigator.pop(context, ThreadAction.pin),
          ),
          ListTile(
            leading: const WpGlyph(Icons.close),
            title: Text(context.words.aiDeleteChat),
            textColor: Theme.of(context).colorScheme.error,
            onTap: () => Navigator.pop(context, ThreadAction.delete),
          ),
        ],
      ),
    ),
  );
}
