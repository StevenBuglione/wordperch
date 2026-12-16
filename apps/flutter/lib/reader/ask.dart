import 'package:flutter/services.dart';
import '../data/free_models.dart';
import 'chat/terms.dart';
import 'chat/model_menu.dart';
import 'package:flutter/material.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../data/conversations.dart';
import '../data/discovery.dart';
import '../kit.dart';
import 'ask_controller.dart';
import 'components.dart';
import 'chat/composer.dart';
import '../domain/chat_history.dart';
import 'library_session.dart';

class AskPage extends StatefulWidget {
  const AskPage(
    this.session, {
    this.book,
    this.question,
    this.thread,
    this.header = false,
    this.onThread,
    super.key,
  });
  final LibrarySession session;
  final bool header;
  final ValueChanged<String>? onThread;
  final CatalogBook? book;
  final String? question, thread;
  @override
  State<AskPage> createState() => _AskPage();
}

class _AskPage extends State<AskPage> {
  late final controller = AskController(
    Conversations(widget.session.api, widget.session.reader.id),
  );
  @override
  void initState() {
    super.initState();
    controller.refreshModels();
    if (widget.book != null) controller.reset(widget.book);
    controller.draft.text = widget.question ?? '';
    if (widget.thread case final id?) controller.load(id);
  }

  @override
  void dispose() {
    controller.dispose();
    super.dispose();
  }

  bool _dialog = false;
  Future<bool> consent() => reviewTerms(
    context,
    FreeModels(widget.session.api, widget.session.reader.id),
  );
  Future<void> models() async {
    if (_dialog || controller.busy) return;
    _dialog = true;
    try {
      final model = await openModels(
        context,
        controller.remote,
        controller.selected?.id,
        loaded: controller.catalog,
      );
      if (!mounted || model == null || !model.enabled) return;
      if (model.free && !await consent()) return;
      if (mounted) await controller.choose(model);
    } finally {
      _dialog = false;
    }
  }

  Future<void> send() async {
    if (_dialog || controller.busy || controller.draft.text.trim().length < 2) {
      return;
    }
    if (controller.selected?.enabled != true) return models();
    FocusManager.instance.primaryFocus?.unfocus();
    await controller.send(consent: consent);
    if (mounted && controller.thread != null) {
      widget.onThread?.call(controller.thread!['id'] as String);
    }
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
      autofocus: !displayOf(context).couch,
      child: ListenableBuilder(
        listenable: controller,
        builder: (c, _) {
          final m = controller;
          final tv = displayOf(context).couch;
          final title =
              m.thread?['title'] as String? ??
              modeName(m.thread?['mode'] as String? ?? 'ask');
          return LayoutBuilder(
            builder: (c, box) {
              final tight = box.maxHeight < 240;
              final insets = tv && widget.header
                  ? const EdgeInsets.symmetric(horizontal: 90, vertical: 40)
                  : EdgeInsets.symmetric(
                      horizontal: 12,
                      vertical: tight ? 0 : 8,
                    );
              final unavailable = widget.thread != null && m.thread == null;
              return Padding(
                padding: insets,
                child: Column(
                  children: [
                    if (widget.header && (!tight || unavailable))
                      Padding(
                        padding: EdgeInsets.symmetric(vertical: tv ? 16 : 0),
                        child: Row(
                          children: [
                            if (!tv)
                              SizedBox(
                                width: 58,
                                child: circle(
                                  'Back',
                                  Icons.arrow_back_ios_new,
                                  () => Navigator.maybePop(context),
                                  flat: true,
                                ),
                              ),
                            Expanded(
                              child: Semantics(
                                header: true,
                                child: text(
                                  title,
                                  tv ? 30 : 16,
                                  color: tv ? white : muted,
                                  lines: 1,
                                  bold: true,
                                  align: tv ? TextAlign.left : TextAlign.center,
                                ),
                              ),
                            ),
                            if (!tv) const SizedBox(width: 58),
                          ],
                        ),
                      ),
                    if (unavailable)
                      Expanded(
                        child: m.error == null
                            ? const Center(
                                child: CircularProgressIndicator.adaptive(),
                              )
                            : Notice(
                                m.error!,
                                retry: () => m.load(widget.thread!),
                              ),
                      )
                    else ...[
                      Expanded(
                        child: GestureDetector(
                          onTap: () =>
                              FocusManager.instance.primaryFocus?.unfocus(),
                          behavior: HitTestBehavior.translucent,
                          child: Align(
                            alignment: Alignment.topCenter,
                            child: ConstrainedBox(
                              constraints: const BoxConstraints(maxWidth: 760),
                              child: m.messages.isEmpty
                                  ? _EmptyChat(m, tv)
                                  : ListView.builder(
                                      keyboardDismissBehavior:
                                          ScrollViewKeyboardDismissBehavior
                                              .onDrag,
                                      reverse: true,
                                      padding: const EdgeInsets.symmetric(
                                        vertical: 12,
                                      ),
                                      itemCount: m.messages.length,
                                      itemBuilder: (_, i) => _Turn(
                                        m.messages[m.messages.length - 1 - i],
                                      ),
                                    ),
                            ),
                          ),
                        ),
                      ),
                      if (m.error != null)
                        text(m.error!, 15, color: gold, lines: tight ? 1 : 2),
                      if (m.busy || m.responding)
                        const LinearProgressIndicator(),
                      ConstrainedBox(
                        constraints: BoxConstraints(
                          maxWidth: tv ? double.infinity : 784,
                          maxHeight:
                              (box.maxHeight -
                                      insets.vertical -
                                      (tight ? 26 : 100))
                                  .clamp(54.0, 410.0),
                        ),
                        child: ChatComposer(m, models: models, send: send),
                      ),
                    ],
                  ],
                ),
              );
            },
          );
        },
      ),
    ),
  );
}

class _EmptyChat extends StatelessWidget {
  const _EmptyChat(this.chat, this.tv);
  final AskController chat;
  final bool tv;
  @override
  Widget build(BuildContext context) {
    final book = chat.bookContext != null ? chat.contextTitle : null;
    final title = chat.thread?['mode'] == 'explain'
        ? 'Explain'
        : book == null
        ? 'Ask about your books'
        : 'Ask about $book';
    return ListView(
      padding: EdgeInsets.fromLTRB(8, tv ? 52 : 36, 8, 12),
      children: [
        text(title, tv ? 40 : 24, bold: true, book: true),
        gap(10),
        text(
          book == null
              ? 'Pick a book, or ask across what you’ve read.'
              : 'Answers use only the pages you’ve read.',
          tv ? 24 : 15,
          color: muted,
        ),
      ],
    );
  }
}

class _Turn extends StatelessWidget {
  const _Turn(this.message);
  final Json message;
  @override
  Widget build(BuildContext context) {
    final reader = message['role'] == 'reader';
    return Align(
      alignment: reader ? Alignment.centerRight : Alignment.centerLeft,
      child: Container(
        margin: const EdgeInsets.symmetric(vertical: 12),
        decoration: reader
            ? pane(radius: 22, fill: Tones.of(context).surface(context))
            : null,
        padding: reader ? const EdgeInsets.all(15) : null,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            for (final p in items(message, 'parts'))
              if (p['type'] == 'text' && p['text'] is String)
                SelectableText(
                  p['text'] as String,
                  style: type(18, height: 1.5, color: Tones.of(context).ink),
                ),
          ],
        ),
      ),
    );
  }
}
