import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/phone_composer.dart';
import '../../ui/wp_glyph.dart';
import '../ask_controller.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../speech_prompt.dart';
import 'phone_input.dart';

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
    this.pick,
    this.talk,
    this.cover,
    this.modelInHeader = false,
    this.phoneAsk = false,
    super.key,
  });
  final AskController controller;
  final VoidCallback models, send;
  final VoidCallback? pick, talk;
  final Widget? cover;
  final bool modelInHeader, phoneAsk;
  @override
  State<ChatComposer> createState() => _ChatComposerState();
}

class _ChatComposerState extends State<ChatComposer> {
  bool editing = false;
  AskController get chat => widget.controller;
  final _editor = GlobalKey();

  void hear(String words) {
    if (chat.busy || chat.responding) return;
    final draft = chat.draft;
    final prefix = draft.text.trimRight();
    final line = prefix.isEmpty ? words : '$prefix $words';
    draft.value = TextEditingValue(
      text: line,
      selection: TextSelection.collapsed(offset: line.length),
    );
  }

  String prompt({required bool phone}) {
    if (chat.messages.isEmpty && chat.selection != null) {
      return context.words.aiPlaceholderExplain;
    }
    if (!widget.modelInHeader && !phone || chat.messages.isNotEmpty) {
      return chatPrompt(chat);
    }
    return chat.bookContext == null
        ? 'Ask anything'
        : context.words.studyAskAboutThisBook;
  }

  Widget phoneField() {
    final hint = prompt(phone: true);
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.enter, meta: true):
            widget.send,
        const SingleActivator(LogicalKeyboardKey.enter, control: true):
            widget.send,
        const SingleActivator(LogicalKeyboardKey.escape): () =>
            FocusManager.instance.primaryFocus?.unfocus(),
      },
      child: Semantics(
        label: hint,
        child: TextField(
          key: _editor,
          controller: chat.draft,
          readOnly: chat.busy,
          minLines: 1,
          maxLines: 6,
          style: type(17, color: Tones.of(context).ink, optical: true),
          onChanged: changed,
          textCapitalization: TextCapitalization.sentences,
          keyboardType: TextInputType.multiline,
          textInputAction: returnAddsLine
              ? TextInputAction.newline
              : TextInputAction.send,
          onSubmitted: (_) => widget.send(),
          decoration: composerInput(context, hint),
        ),
      ),
    );
  }

  void changed(String s) {
    if (s == '@') {
      chat.draft.clear();
      widget.models();
    }
  }

  Widget field(bool tv, bool short) {
    final hint = prompt(phone: false);
    if (tv && !editing) {
      return ValueListenableBuilder(
        valueListenable: chat.draft,
        builder: (context, value, _) {
          final label = value.text.isEmpty ? hint : value.text;
          return Press(
            label,
            () => setState(() => editing = true),
            Builder(
              builder: (context) {
                final on = Focus.of(context).hasPrimaryFocus;
                final tones = Tones.of(context);
                return AnimatedContainer(
                  duration: motion(context, 150),
                  alignment: Alignment.centerLeft,
                  decoration: BoxDecoration(
                    color: on ? tones.ink : Colors.transparent,
                    borderRadius: BorderRadius.circular(36),
                  ),
                  padding: const EdgeInsets.symmetric(horizontal: 20),
                  height: 68,
                  child: text(
                    label,
                    28,
                    color: on
                        ? tones.canvas
                        : value.text.isEmpty
                        ? tones.secondary
                        : tones.ink,
                    lines: 1,
                  ),
                );
              },
            ),
            first: true,
            grow: false,
            solidFocus: true,
          );
        },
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
          textAlignVertical: widget.phoneAsk ? TextAlignVertical.center : null,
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
              child: Text(
                hint,
                style: widget.phoneAsk
                    ? type(17, color: Tones.of(context).secondary)
                    : null,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ),
            hintMaxLines: 1,
            contentPadding: EdgeInsets.symmetric(
              horizontal: tv
                  ? 28
                  : widget.phoneAsk && widget.pick == null
                  ? 12
                  : 4,
              vertical: tv ? 14 : 11.5,
            ),
          ),
        ),
      ),
    );
  }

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
        if (!tv || widget.pick != null)
          IconButton(
            tooltip: 'Don’t include $label',
            onPressed: chat.busy
                ? null
                : tv
                ? () => chat.selectBook(null)
                : chat.removeBook,
            icon: const WpGlyph(Icons.close, size: 17),
          ),
      ],
    ),
  );
  @override
  Widget build(BuildContext context) {
    final display = displayOf(context);
    final tv = display.couch;
    if (display.mobile) {
      return PhoneChatInput(
        chat,
        field: phoneField(),
        models: widget.models,
        send: widget.send,
        hear: hear,
        pick: widget.pick,
        talk: widget.talk,
        cover: widget.cover,
      );
    }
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
        final cramped = box.maxHeight < 112;
        final inline = widget.modelInHeader || box.maxWidth >= 620 || cramped;
        final canPick = widget.pick != null && !chat.busy;
        final pick = !canPick
            ? null
            : circle(
                context.words.notesChooseBook,
                Icons.add_rounded,
                widget.pick!,
                size: tv ? 62 : 44,
                flat: true,
              );
        final mic = SpeechPrompt(
          context.words.settingsSpeakQuestion,
          hear,
          tv: tv,
          waveform: widget.phoneAsk || tv,
        );
        final actions = Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if ((!cramped || widget.phoneAsk) &&
                box.maxWidth >= 292 &&
                !chat.responding &&
                !chat.busy)
              mic,
            if ((widget.phoneAsk || tv) && !chat.responding)
              ValueListenableBuilder(
                valueListenable: chat.draft,
                builder: (_, value, _) => chat.busy
                    ? const SizedBox.shrink()
                    : value.text.trim().length >= (tv ? 1 : 2)
                    ? send
                    : const SizedBox.shrink(),
              )
            else if (!tv || chat.responding)
              send,
          ],
        );
        final editor = ConstrainedBox(
          constraints: BoxConstraints(
            minHeight: 44,
            maxHeight:
                (box.maxHeight -
                        (label == null
                            ? 0
                            : tv
                            ? 106
                            : 56) -
                        (inline ? 10 : 44))
                    .clamp(44.0, 156.0),
          ),
          child: field(tv, cramped),
        );
        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (label != null && !cramped && box.maxHeight >= (tv ? 190 : 148))
              Padding(
                padding: const EdgeInsets.only(bottom: 6),
                child: Align(widthFactor: 1, child: scope(label, tv)),
              ),
            Flexible(
              child: Container(
                padding: EdgeInsets.symmetric(
                  horizontal: tv ? 12 : 6,
                  vertical: cramped ? 1 : 5,
                ),
                decoration: pane(
                  radius: tv ? 40 : 29,
                  fill: widget.phoneAsk && chat.origin != null
                      ? Color.alphaBlend(
                          Tones.of(context).control,
                          Tones.of(context).raised,
                        )
                      : Tones.of(context).raised,
                ),
                child: inline
                    ? Row(
                        children: [
                          ?pick,
                          Expanded(child: editor),
                          if (!widget.modelInHeader)
                            ConstrainedBox(
                              constraints: BoxConstraints(
                                maxWidth: box.maxWidth * .28,
                              ),
                              child: ChatModel(
                                chat,
                                widget.models,
                                tv: tv,
                                quiet: widget.phoneAsk || tv,
                              ),
                            ),
                          actions,
                        ],
                      )
                    : Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Flexible(
                            child: Row(
                              children: [
                                ?pick,
                                Expanded(child: editor),
                              ],
                            ),
                          ),
                          Row(
                            children: [
                              Flexible(
                                child: Align(
                                  alignment: Alignment.centerLeft,
                                  child: ChatModel(chat, widget.models),
                                ),
                              ),
                              actions,
                            ],
                          ),
                        ],
                      ),
              ),
            ),
          ],
        );
      },
    );
  }
}

class ChatModel extends StatelessWidget {
  const ChatModel(
    this.chat,
    this.models, {
    this.tv = false,
    this.quiet = false,
    super.key,
  });
  final AskController chat;
  final VoidCallback models;
  final bool tv, quiet;
  @override
  Widget build(BuildContext context) => TextButton(
    style: quiet
        ? TextButton.styleFrom(
            foregroundColor: Tones.of(context).secondary,
            padding: const EdgeInsets.symmetric(horizontal: 5),
            minimumSize: const Size(44, 44),
            visualDensity: VisualDensity.standard,
            tapTargetSize: MaterialTapTargetSize.shrinkWrap,
          )
        : null,
    onPressed: chat.busy ? null : models,
    child: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Flexible(
          child: text(
            quiet && chat.selected != null && !chat.selected!.owner.free
                ? chat.selected!.label
                : chat.selected?.chip ?? context.words.aiChooseModel,
            tv
                ? 26
                : quiet
                ? 14
                : 15,
            color: quiet ? Tones.of(context).secondary : white,
            lines: 1,
            bold: !quiet,
          ),
        ),
        WpGlyph(Icons.expand_more, size: tv ? 26 : 18),
      ],
    ),
  );
}
