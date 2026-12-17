import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../../kit.dart';
import '../components.dart';
import '../ask_controller.dart';

String chatPrompt(AskController m) {
  if (m.messages.isNotEmpty) return 'Ask a follow-up';
  return switch (m.mode) {
    'explain' => 'Ask about this passage',
    'words' => 'Ask about a word',
    'recap' => 'What should the recap cover?',
    'study' => 'What should the quiz cover?',
    _ =>
      m.bookContext == null
          ? 'Ask anything about your books'
          : 'Ask about ${m.contextTitle}',
  };
}

class ChatComposer extends StatefulWidget {
  const ChatComposer(
    this.controller, {
    required this.models,
    required this.send,
    super.key,
  });
  final AskController controller;
  final VoidCallback models, send;
  @override
  State<ChatComposer> createState() => _ChatComposerState();
}

class _ChatComposerState extends State<ChatComposer> {
  bool editing = false;
  AskController get chat => widget.controller;
  void changed(String s) {
    if (s == '@') {
      chat.draft.clear();
      widget.models();
    }
  }

  Widget field(bool tv, bool short) {
    final hint = chatPrompt(chat);
    if (tv && !editing) {
      final label = chat.draft.text.isEmpty ? hint : chat.draft.text;
      return Press(
        label,
        () => setState(() => editing = true),
        Container(
          alignment: Alignment.centerLeft,
          decoration: pane(),
          padding: const EdgeInsets.symmetric(horizontal: 28),
          height: 64,
          child: text(label, 26, lines: 1),
        ),
        first: true,
      );
    }
    return Focus(
      onFocusChange: (f) {
        if (tv && !f && mounted && editing) setState(() => editing = false);
      },
      onKeyEvent: (node, event) {
        if (event is KeyDownEvent &&
            event.logicalKey == LogicalKeyboardKey.escape) {
          FocusManager.instance.primaryFocus?.unfocus();
          return KeyEventResult.handled;
        }
        return KeyEventResult.ignored;
      },
      child: Semantics(
        label: hint,
        child: TextField(
          autofocus: tv,
          controller: chat.draft,
          enabled: !chat.busy,
          minLines: 1,
          maxLines: tv || short ? 1 : 6,
          style: type(tv ? 26 : 17, color: Tones.of(context).ink),
          onChanged: changed,
          textInputAction: TextInputAction.send,
          onSubmitted: (_) {
            if (tv) setState(() => editing = false);
            widget.send();
          },
          decoration: InputDecoration(
            filled: false,
            border: InputBorder.none,
            isDense: true,
            hint: ExcludeSemantics(
              child: Text(hint, maxLines: 1, overflow: TextOverflow.ellipsis),
            ),
            hintMaxLines: 1,
            contentPadding: EdgeInsets.symmetric(
              horizontal: tv ? 28 : 4,
              vertical: tv ? 14 : 8,
            ),
          ),
        ),
      ),
    );
  }

  Widget model(bool tv) => TextButton(
    onPressed: chat.busy ? null : widget.models,
    child: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Flexible(
          child: text(
            chat.selected?.chip ?? 'Choose a model',
            tv ? 26 : 15,
            lines: 1,
            bold: true,
          ),
        ),
        WpGlyph(Icons.expand_more, size: tv ? 26 : 18),
      ],
    ),
  );
  Widget scope(String label, bool tv) => Container(
    padding: EdgeInsets.only(
      left: tv ? 20 : 10,
      right: tv ? 20 : 0,
      top: tv ? 12 : 0,
      bottom: tv ? 12 : 0,
    ),
    decoration: pane(radius: tv ? 28 : 10),
    child: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Flexible(child: text(label, tv ? 24 : 14, lines: 1)),
        if (!tv)
          IconButton(
            tooltip: 'Don’t include $label',
            onPressed: chat.busy ? null : chat.removeBook,
            icon: const WpGlyph(Icons.close, size: 17),
          ),
      ],
    ),
  );
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final label = chat.bookContext?['label'] as String?;
    final send = chat.responding
        ? circle(
            context.words.aiStop,
            Icons.stop_rounded,
            chat.stop,
            primary: true,
          )
        : ValueListenableBuilder(
            valueListenable: chat.draft,
            builder: (c, value, _) => circle(
              context.words.aiSend,
              Icons.arrow_upward,
              widget.send,
              primary: value.text.trim().isNotEmpty,
            ),
          );
    return LayoutBuilder(
      builder: (c, box) {
        final short = box.maxHeight < 215;
        return DecoratedBox(
          decoration: pane(
            radius: tv ? 40 : 24,
            fill: Tones.of(context).raised,
          ),
          child: Padding(
            padding: EdgeInsets.symmetric(
              horizontal: tv ? 10 : 14,
              vertical: short ? 3 : 10,
            ),
            child: tv
                ? Row(
                    spacing: 12,
                    children: [
                      if (label != null) Flexible(child: scope(label, true)),
                      if (chat.responding)
                        action(
                          context.words.aiStop,
                          Icons.stop_rounded,
                          chat.stop,
                          tv: true,
                        ),
                      Expanded(flex: 2, child: field(true, false)),
                      Flexible(child: model(true)),
                    ],
                  )
                : short
                ? Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      if (label != null && box.maxHeight >= 112)
                        Align(
                          alignment: Alignment.centerLeft,
                          child: scope(label, false),
                        ),
                      Row(
                        children: [
                          Flexible(child: model(false)),
                          Expanded(flex: 2, child: field(false, true)),
                          send,
                        ],
                      ),
                    ],
                  )
                : Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 6,
                    children: [
                      if (label != null) scope(label, false),
                      ConstrainedBox(
                        constraints: BoxConstraints(
                          maxHeight:
                              (box.maxHeight - (label == null ? 86 : 142))
                                  .clamp(38.0, 190.0),
                        ),
                        child: field(false, false),
                      ),
                      Row(
                        mainAxisAlignment: MainAxisAlignment.spaceBetween,
                        children: [
                          Flexible(child: model(false)),
                          send,
                        ],
                      ),
                    ],
                  ),
          ),
        );
      },
    );
  }
}
