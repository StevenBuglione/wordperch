import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/conversations.dart';
import '../data/free_models.dart';
import '../kit.dart';
import '../ui/spoken_barrier.dart';
import 'ask_controller.dart';
import 'chat/composer.dart';
import 'chat/empty.dart';
import 'chat/model_menu.dart';
import 'chat/pick_book.dart';
import 'chat/terms.dart';
import 'chat/transcript.dart';
import 'intelligence/accounts.dart';
import 'library_session.dart';

class AskPage extends StatefulWidget {
  const AskPage(
    this.session, {
    this.book,
    this.question,
    this.askNow = false,
    super.key,
  });
  final LibrarySession session;

  final bool askNow;
  final CatalogBook? book;
  final String? question;
  @override
  State<AskPage> createState() => AskPageState();
}

class AskPageState extends State<AskPage> {
  late final controller = AskController(
    Conversations(widget.session.api, widget.session.reader.id),
    feed: widget.session.activity,
  );

  @override
  void initState() {
    super.initState();
    final ready = controller.refreshModels();
    if (widget.book != null) controller.reset(widget.book);
    controller.draft.text = widget.question ?? '';
    final first = widget.question;
    if (widget.askNow && first != null) {
      WidgetsBinding.instance.addPostFrameCallback((_) async {
        await ready;
        if (!mounted ||
            ModalRoute.of(context)?.isCurrent != true ||
            controller.draft.text != first ||
            controller.thread != null ||
            controller.busy ||
            !controller.includeBook) {
          return;
        }
        await send();
      });
    }
  }

  @override
  void dispose() {
    controller.dispose();
    super.dispose();
  }

  final _input = GlobalKey();
  bool _dialog = false;
  Future<bool> consent() => reviewTerms(
    context,
    FreeModels(widget.session.api, widget.session.reader.id),
  );
  Future<void> models() async {
    if (_dialog || controller.busy) return;
    _dialog = true;
    try {
      var connect = false;
      final model = await openModels(
        context,
        controller.remote,
        controller.selected?.id,
        loaded: controller.catalog,
        connect: widget.session.api.isDisplay
            ? null
            : () {
                connect = true;
              },
      );
      if (connect && mounted && model == null) {
        final body = IntelligenceAccounts(widget.session, fromChat: true);
        await showSpokenDialog<void>(
          context: context,
          builder: (c) => Dialog(
            backgroundColor: Tones.of(c).raised,
            child: SizedBox(
              width: 540,
              height: 640,
              child: Padding(padding: const EdgeInsets.all(18), child: body),
            ),
          ),
        );
        if (mounted) await controller.refreshModels();
        return;
      }
      if (!mounted || model == null || !model.enabled) return;
      if (model.free && !await consent()) return;
      if (mounted) await controller.choose(model);
    } finally {
      _dialog = false;
    }
  }

  Future<void> pickBook() async {
    if (_dialog || controller.busy || controller.thread != null) {
      return;
    }
    _dialog = true;
    FocusManager.instance.primaryFocus?.unfocus();
    try {
      final choice = await chooseChatBook(context, widget.session, controller);
      if (!mounted ||
          choice == null ||
          controller.busy ||
          controller.thread != null) {
        return;
      }
      if (choice.prompt != null && controller.draft.text.isNotEmpty) return;
      controller.selectBook(choice.book);
      if (choice.prompt case final line?) {
        controller.draft.value = TextEditingValue(
          text: line,
          selection: TextSelection.collapsed(offset: line.length),
        );
      }
    } finally {
      _dialog = false;
    }
  }

  Future<void> send([String? prompt]) async {
    if (_dialog ||
        controller.busy ||
        (prompt ?? controller.draft.text).trim().length < 2) {
      return;
    }
    if (controller.selected?.enabled != true) return models();
    FocusManager.instance.primaryFocus?.unfocus();
    await controller.send(consent: consent, question: prompt);
  }

  @override
  Widget build(BuildContext context) => CallbackShortcuts(
    bindings: {
      const SingleActivator(
        LogicalKeyboardKey.keyM,
        control: true,
        shift: true,
      ): models,
      const SingleActivator(LogicalKeyboardKey.keyM, meta: true, shift: true):
          models,
    },
    child: Focus(
      child: ListenableBuilder(
        listenable: controller,
        builder: (c, _) {
          final m = controller;
          return LayoutBuilder(
            builder: (c, box) {
              final tight = box.maxHeight < 240;
              final insets = EdgeInsets.symmetric(
                horizontal: 12,
                vertical: tight ? 0 : 8,
              );
              final freeContext = m.thread == null;
              final composer = ChatComposer(
                m,
                key: _input,
                models: models,
                send: send,
                pick: freeContext ? pickBook : null,
              );
              final content = Padding(
                padding: insets,
                child: Column(
                  children: [
                    Expanded(
                      child: GestureDetector(
                        excludeFromSemantics: true,
                        onTap: () =>
                            FocusManager.instance.primaryFocus?.unfocus(),
                        behavior: HitTestBehavior.translucent,
                        child: Align(
                          alignment: Alignment.topCenter,
                          child: ConstrainedBox(
                            constraints: const BoxConstraints(maxWidth: 1040),
                            child: m.messages.isEmpty && !m.responding
                                ? EmptyChat(
                                    m,
                                    true,
                                    session: widget.session,
                                    choose: freeContext ? pickBook : null,
                                  )
                                : Transcript(m, send),
                          ),
                        ),
                      ),
                    ),
                    if (m.error != null)
                      text(
                        m.error!,
                        15,
                        color: Tones.of(context).notice,
                        lines: tight ? 1 : 2,
                      ),
                    if (m.busy || m.responding) const LinearProgressIndicator(),
                    ConstrainedBox(
                      constraints: BoxConstraints(
                        maxWidth: 1060,
                        maxHeight:
                            (box.maxHeight -
                                    insets.vertical -
                                    (tight ? 26 : 100))
                                .clamp(54.0, 410.0),
                      ),
                      child: composer,
                    ),
                  ],
                ),
              );
              return content;
            },
          );
        },
      ),
    ),
  );
}
