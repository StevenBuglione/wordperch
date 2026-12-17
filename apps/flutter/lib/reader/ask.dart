import 'i18n/language.dart';
import '../domain/reading_question.dart';
import 'chat/message.dart';
import 'intelligence/accounts.dart';
import 'package:flutter/services.dart';
import '../data/free_models.dart';
import 'chat/terms.dart';
import 'chat/model_menu.dart';
import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../data/conversations.dart';
import 'chat/transcript.dart';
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
    this.askNow = false,
    this.origin,
    this.paneHeader,
    this.thread,
    this.header = false,
    this.onThread,
    super.key,
  });
  final LibrarySession session;
  final bool header;

  /// Only an explicit, in-app question action can send on entry. Browser
  /// links and restored routes always leave the question as a draft.
  final bool askNow;
  final ReadingQuestion? origin;
  final Widget Function(String title)? paneHeader;
  final ValueChanged<String>? onThread;
  final CatalogBook? book;
  final String? question, thread;
  @override
  State<AskPage> createState() => _AskPage();
}

class _AskPage extends State<AskPage> {
  late final controller = AskController(
    Conversations(widget.session.api, widget.session.reader.id),
    feed: widget.session.activity,
    origin: widget.origin,
  );
  @override
  void initState() {
    super.initState();
    final ready = controller.refreshModels();
    if (widget.book != null) controller.reset(widget.book);
    controller.draft.text = widget.question ?? '';
    if (widget.thread case final id?) controller.load(id);
    final first = widget.question;
    if (widget.askNow && first != null && widget.thread == null) {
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
      if (connect && mounted) {
        final body = IntelligenceAccounts(widget.session, fromChat: true);
        final d = displayOf(context);
        if (d.mobile) {
          await showPanel<void>(
            context,
            SizedBox(
              height: MediaQuery.sizeOf(context).height * .73,
              child: body,
            ),
          );
        } else {
          await showDialog<void>(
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
        }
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

  Future<void> send([String? prompt]) async {
    if (_dialog ||
        controller.busy ||
        (prompt ?? controller.draft.text).trim().length < 2) {
      return;
    }
    if (controller.selected?.enabled != true) return models();
    FocusManager.instance.primaryFocus?.unfocus();
    await controller.send(consent: consent, question: prompt);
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
          final title = m.thread?['title'] as String? ?? modeName(m.mode);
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
                    if (widget.paneHeader != null)
                      widget.paneHeader!(title)
                    else if (widget.header && (!tight || unavailable))
                      Padding(
                        padding: EdgeInsets.symmetric(vertical: tv ? 16 : 0),
                        child: Row(
                          children: [
                            if (!tv)
                              SizedBox(
                                width: 58,
                                child: circle(
                                  context.words.commonBack,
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
                              child: m.messages.isEmpty && !m.responding
                                  ? _EmptyChat(m, tv)
                                  : Transcript(m, send),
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
                                      (widget.paneHeader != null
                                          ? 66
                                          : tight
                                          ? 26
                                          : 100))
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
    final title = chat.mode == 'explain'
        ? 'Explain'
        : book == null
        ? 'Ask about your books'
        : 'Ask about $book';
    return ListView(
      padding: EdgeInsets.fromLTRB(8, tv ? 52 : 36, 8, 12),
      children: [
        if (chat.selection?['quote'] case final String quote) ...[
          SelectionQuote(quote),
          gap(10),
        ],
        text(title, tv ? 40 : 24, bold: true, book: true),
        gap(10),
        text(
          book == null
              ? context.words.aiEmptyAnyNote
              : context.words.aiEmptyBookNote,
          tv ? 24 : 15,
          color: muted,
        ),
      ],
    );
  }
}
