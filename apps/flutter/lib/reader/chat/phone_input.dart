import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../../ui/phone_composer.dart';
import '../ask_controller.dart';
import '../i18n/language.dart';
import '../speech_prompt.dart';
import 'phone_context.dart';

class PhoneChatInput extends StatelessWidget {
  const PhoneChatInput(
    this.chat, {
    required this.field,
    required this.models,
    required this.send,
    required this.hear,
    this.pick,
    this.talk,
    this.cover,
    super.key,
  });

  final AskController chat;
  final Widget field;
  final Widget? cover;
  final VoidCallback models, send;
  final ValueChanged<String> hear;
  final VoidCallback? pick, talk;

  Widget _action(BuildContext context) {
    final words = context.words;
    return ValueListenableBuilder(
      valueListenable: chat.draft,
      builder: (context, value, _) {
        if (chat.busy) {
          return ComposerAction(
            words.aiSend,
            Icons.arrow_upward,
            null,
            waiting: true,
          );
        }
        if (chat.responding) {
          return ComposerAction(words.aiStop, Icons.stop_rounded, chat.stop);
        }
        final draft = value.text.trim();
        if (draft.isEmpty && talk != null) {
          return ComposerAction(words.readerTalk, Icons.graphic_eq, talk);
        }
        return ComposerAction(
          words.aiSend,
          Icons.arrow_upward,
          draft.length < 2 ? null : send,
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final idle = !chat.busy && !chat.responding;
    final model = chat.selected;
    return LayoutBuilder(
      builder: (context, box) {
        final wide = displayOf(context).short && box.maxWidth >= 520;
        final compact = box.maxHeight < (wide ? 52 : 148);
        return PhoneComposer(
          compact: compact,
          wide: wide,
          attachment:
              box.maxHeight >= (wide ? 104 : 208) && ChatAttachment.shown(chat)
              ? ChatAttachment(chat, cover)
              : null,
          add: pick == null || !idle
              ? null
              : ComposerButton(words.notesChooseBook, Icons.add_rounded, pick!),
          choice: ComposerChoice(
            model == null
                ? words.aiChooseModel
                : model.owner.free
                ? model.chip
                : model.label,
            chat.busy ? null : models,
          ),
          voice: idle && box.maxWidth >= 292
              ? SpeechPrompt(
                  words.settingsSpeakQuestion,
                  hear,
                  inComposer: true,
                )
              : null,
          field: field,
          action: _action(context),
        );
      },
    );
  }
}
