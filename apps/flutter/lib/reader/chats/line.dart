import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:material_ui/material_ui.dart';

import '../../domain/chat_shelf.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/pane_stack.dart';
import '../../ui/shimmer.dart';
import '../../ui/wp_glyph.dart';
import '../composer/draft_words.dart';
import '../i18n/language.dart';
import 'words.dart';

class ChatTitle extends StatelessWidget {
  const ChatTitle(
    this.id,
    this.title, {
    this.size = 17,
    this.lines = 1,
    this.weight = FontWeight.w600,
    this.lands = false,
    super.key,
  });
  final String id, title;
  final double size;
  final int lines;
  final FontWeight weight;
  final bool lands;

  @override
  Widget build(BuildContext context) => SharedPiece(
    ('title', id),
    lands: lands,
    fades: true,
    size: size,
    flight: (context, t, from, to) => LayoutBuilder(
      builder: (context, box) => OverflowBox(
        alignment: AlignmentDirectional.centerStart,
        minWidth: 0,
        maxWidth: box.maxWidth + 48,
        minHeight: 0,
        maxHeight: double.infinity,
        child: Opacity(
          opacity: math.max(1 - t / .16, (t - .72) / .28).clamp(0.0, 1.0),
          child: _words(lerpDouble(from, to, t)!, 1),
        ),
      ),
    ),
    child: _words(size, lines),
  );

  Widget _words(double size, int lines) => text(
    title,
    size,
    weight: weight,
    tracking: size * -.017,
    height: 1.22,
    lines: lines,
  );
}

class ChatLine extends StatelessWidget {
  const ChatLine(
    this.chat,
    this.now, {
    this.leading = false,
    this.timed = true,
    this.snug = false,
    this.words = '',
    this.lines = 2,
    super.key,
  });
  final SavedChat chat;
  final int lines;
  final DateTime now;
  final bool leading, timed, snug;
  final String words;

  static String label(BuildContext context, SavedChat chat, DateTime now) => [
    chatName(context, chat),
    if (chat.live) context.words.aiChatsWriting,
    if (chat.unread) context.words.aiChatsUnread,
    if (chat.pinned) context.words.aiGroupPinned,
    if (chat.draft case final draft?)
      '${context.words.aiChatsDraft}, $draft'
    else
      ?chatSaid(context, chat),
    if (chat.books.isNotEmpty) bookLine(context, chat.books),
    chatTime(context, chat.at, now),
  ].join(', ');

  @override
  Widget build(BuildContext context) {
    final large = largeWords(context);
    final time = text(
      chatTime(context, chat.at, now),
      14,
      color: muted,
      tracking: -.05,
      lines: 1,
      phone: PhoneText.note,
    );
    final said = chat.live
        ? Shimmer(
            text(
              context.words.aiChatsWriting,
              16,
              lines: 1,
              phone: PhoneText.second,
            ),
          )
        : chat.draft != null && chat.found == null
        ? DraftWords(
            chat.draft!,
            size: onPhone(
              context,
              15,
              leading
                  ? 18
                  : snug
                  ? 16
                  : 16.5,
            ),
            lines: lines,
            book: !displayOf(context).mobile,
          )
        : FoundWords(
            chat.found ??
                gist(chatSaid(context, chat) ?? '', limit: leading ? 78 : 96),
            words,
            size: onPhone(
              context,
              15,
              leading
                  ? 18
                  : snug
                  ? 16
                  : 16.5,
            ),
            lines: lines,
          );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: _Dotted(
                chat.unread,
                top: leading ? 8 : 6.5,
                ChatTitle(
                  chat.id,
                  chatName(context, chat),
                  size: leading ? 20 : 17,
                  weight: leading ? FontWeight.w700 : FontWeight.w600,
                  lines: leading || snug || large ? 2 : 1,
                ),
              ),
            ),
            if (chat.pinned)
              const Padding(
                padding: EdgeInsetsDirectional.only(start: 8, top: 3),
                child: WpGlyph(Icons.push_pin, size: 14, color: muted),
              ),
            if (timed && !large)
              Padding(
                padding: const EdgeInsetsDirectional.only(start: 10, top: 3),
                child: time,
              ),
          ],
        ),
        if (chat.live || (chat.draft ?? chat.found ?? chat.said) != null) ...[
          gap(leading ? 5 : 2),
          said,
        ],
        if (large) ...[gap(3), time],
      ],
    );
  }
}

class _Dotted extends StatelessWidget {
  const _Dotted(this.on, this.child, {required this.top});
  final bool on;
  final double top;
  final Widget child;

  @override
  Widget build(BuildContext context) => Stack(
    clipBehavior: Clip.none,
    children: [
      child,
      if (on)
        PositionedDirectional(
          start: -13,
          top: top,
          child: SizedBox.square(
            dimension: 8,
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: Tones.of(context).accent,
                shape: BoxShape.circle,
              ),
            ),
          ),
        ),
    ],
  );
}

class FoundWords extends StatelessWidget {
  const FoundWords(
    this.line,
    this.words, {
    required this.size,
    this.lines = 1,
    super.key,
  });
  final String line, words;
  final double size;
  final int lines;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final tall = displayOf(context).roomy ? 1.36 : 1.28;
    final shown = windowed(line, words);
    final spots = foundIn(shown, words);
    if (spots.isEmpty) {
      return text(
        shown,
        size,
        book: !displayOf(context).mobile,
        color: muted,
        height: tall,
        lines: lines,
      );
    }
    final quiet = type(
      size,
      book: !displayOf(context).mobile,
      color: tone.secondary,
      height: tall,
    );
    final loud = quiet.copyWith(
      color: tone.ink,
      fontWeight: FontWeight.w600,
      fontVariations: type(
        size,
        book: !displayOf(context).mobile,
        weight: FontWeight.w600,
      ).fontVariations,
    );
    var at = 0;
    return Text.rich(
      TextSpan(
        style: quiet,
        children: [
          for (final (from, to) in spots) ...[
            TextSpan(text: shown.substring(at, from)),
            TextSpan(text: shown.substring(from, at = to), style: loud),
          ],
          TextSpan(text: shown.substring(at)),
        ],
      ),
      maxLines: lines,
      overflow: TextOverflow.ellipsis,
    );
  }
}

class PinnedLine extends StatelessWidget {
  const PinnedLine(this.chat, {super.key});
  final SavedChat chat;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Row(
      children: [
        WpGlyph(
          Icons.push_pin,
          size: MediaQuery.textScalerOf(context).scale(13).clamp(13, 21),
          color: chat.unread ? tone.accent : tone.secondary,
        ),
        gap(6),
        Expanded(
          child: text(
            chatName(context, chat),
            15,
            weight: chat.unread ? FontWeight.w600 : FontWeight.w500,
            color: tone.coverCaption,
            tracking: -.15,
            lines: 1,
          ),
        ),
        if (chat.draft != null) ...[
          gap(8),
          text(
            context.words.aiChatsDraft,
            14,
            color: tone.accent,
            phone: PhoneText.second,
          ),
        ],
      ],
    );
  }
}
