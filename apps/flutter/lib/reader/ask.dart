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
import 'library_grid.dart';
import 'library_session.dart';

class AskPage extends StatefulWidget {
  const AskPage(
    this.session, {
    this.book,
    this.question,
    this.thread,
    this.onContext,
    super.key,
  });
  final LibrarySession session;
  final void Function(String?, CatalogBook?)? onContext;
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
    if (_dialog || controller.busy) return;
    if (controller.selected?.enabled != true) return models();
    FocusManager.instance.primaryFocus?.unfocus();
    await controller.send(consent: consent);
    if (mounted && controller.thread != null) {
      widget.onContext?.call(controller.thread!['id'] as String, null);
    }
  }

  Future<void> history() async {
    final item = await showPanel<String>(
      context,
      Pending(
        controller.remote.history(),
        (threads) => threads.isEmpty
            ? const Notice('Your conversations will appear here.')
            : Column(
                children: [
                  for (final t in threads)
                    ListTile(
                      title: Text(t['title'] as String),
                      subtitle: t['bookTitle'] == null
                          ? null
                          : Text(t['bookTitle'] as String),
                      trailing: t['pinned'] == true
                          ? const Icon(Icons.push_pin_outlined)
                          : null,
                      onTap: () => Navigator.pop(context, t['id'] as String),
                    ),
                ],
              ),
      ),
    );
    if (item != null && mounted) {
      await controller.load(item);
      if (mounted && controller.thread?['id'] == item) {
        widget.onContext?.call(item, null);
      }
    }
  }

  Future<void> book() async {
    final b = await showPage<CatalogBook>(
      context,
      Subpage(
        'Ask about a book',
        LibraryGrid(
          widget.session,
          (b) => Navigator.pop(context, b),
          autofocus: true,
        ),
      ),
    );
    if (mounted && b != null) {
      controller.reset(b);
      widget.onContext?.call(null, b);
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
          return Padding(
            padding: const EdgeInsets.fromLTRB(14, 10, 14, 12),
            child: Column(
              children: [
                Row(
                  children: [
                    circle('Conversations', Icons.history, history),
                    gap(12),
                    Expanded(
                      child: text(
                        m.contextTitle ?? 'Ask',
                        19,
                        bold: true,
                        lines: 1,
                        align: TextAlign.center,
                      ),
                    ),
                    circle('New conversation', Icons.edit_square, () {
                      m.reset();
                      widget.onContext?.call(null, null);
                    }),
                  ],
                ),
                Expanded(
                  child: Center(
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 740),
                      child: m.messages.isEmpty
                          ? Center(
                              child: SingleChildScrollView(
                                child: text(
                                  m.contextTitle == null
                                      ? 'What are you curious about?'
                                      : 'What would you like to explore?',
                                  32,
                                  book: true,
                                  align: TextAlign.center,
                                ),
                              ),
                            )
                          : ListView.builder(
                              reverse: true,
                              padding: const EdgeInsets.symmetric(vertical: 20),
                              itemCount: m.messages.length,
                              itemBuilder: (_, i) =>
                                  _Turn(m.messages[m.messages.length - 1 - i]),
                            ),
                    ),
                  ),
                ),
                if (m.error != null) text(m.error!, 15, color: gold),
                if (m.busy || m.responding) const LinearProgressIndicator(),
                ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 760),
                  child: Column(
                    children: [
                      Row(
                        children: [
                          Flexible(
                            child: TextButton(
                              onPressed: m.busy ? null : models,
                              child: Row(
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  Flexible(
                                    child: Text(
                                      m.selected?.chip ?? 'Choose a model',
                                      overflow: TextOverflow.ellipsis,
                                    ),
                                  ),
                                  const Icon(Icons.expand_more, size: 18),
                                ],
                              ),
                            ),
                          ),
                        ],
                      ),
                      DecoratedBox(
                        decoration: pane(
                          radius: 28,
                          fill: Tones.of(context).surface(context),
                        ),
                        child: Padding(
                          padding: const EdgeInsets.all(5),
                          child: Row(
                            children: [
                              circle('New chat about a book', Icons.add, book),
                              gap(8),
                              Expanded(
                                child: TextField(
                                  controller: m.draft,
                                  enabled: !m.busy,
                                  minLines: 1,
                                  maxLines: 5,
                                  decoration: const InputDecoration.collapsed(
                                    hintText: 'Ask anything',
                                  ),
                                ),
                              ),
                              if (m.responding)
                                circle(
                                  'Stop',
                                  Icons.stop_rounded,
                                  m.stop,
                                  primary: true,
                                )
                              else
                                circle(
                                  'Send',
                                  Icons.arrow_upward,
                                  send,
                                  primary: true,
                                ),
                            ],
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          );
        },
      ),
    ),
  );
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
