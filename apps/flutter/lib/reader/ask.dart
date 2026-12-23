import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/conversations.dart';
import '../data/free_models.dart';
import '../domain/chat_history.dart';
import '../domain/reading_question.dart';
import '../kit.dart';
import 'artwork.dart';
import 'ask_controller.dart';
import 'chat/composer.dart';
import 'chat/empty.dart';
import 'chat/model_menu.dart';
import 'chat/phone_context.dart';
import 'chat/pick_book.dart';
import 'chat/read_further.dart';
import 'chat/terms.dart';
import 'chat/transcript.dart';
import 'chat/welcome.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'intelligence/accounts.dart';
import 'library_session.dart';
import 'phone_chrome.dart';
import 'voice/talk.dart';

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
    this.onDraftChanged,
    this.resume,
    super.key,
  });
  final LibrarySession session;
  final bool header;
  final AskController? resume;

  final bool askNow;
  final ReadingQuestion? origin;
  final Widget Function(String title)? paneHeader;
  final ValueChanged<String>? onThread;
  final ValueChanged<bool>? onDraftChanged;
  final CatalogBook? book;
  final String? question, thread;
  @override
  State<AskPage> createState() => AskPageState();
}

class AskPageState extends State<AskPage> {
  bool _parked = false;
  AskController park() {
    _parked = true;
    controller.draft.removeListener(draftChanged);
    return controller;
  }

  late final controller =
      widget.resume ??
      AskController(
        Conversations(widget.session.api, widget.session.reader.id),
        feed: widget.session.activity,
        origin: widget.origin,
      );
  void draftChanged() {
    widget.onDraftChanged?.call(controller.draft.text.trim().isNotEmpty);
  }

  @override
  void initState() {
    super.initState();
    if (widget.resume != null) {
      controller.draft.addListener(draftChanged);
      draftChanged();
      unawaited(controller.refreshModels());
      return;
    }
    final ready = controller.refreshModels();
    if (widget.book != null) controller.reset(widget.book);
    controller.draft.addListener(draftChanged);
    controller.draft.text = widget.question ?? '';
    if (widget.thread case final id?) unawaited(controller.load(id));
    final first = widget.question;
    if (widget.askNow && first != null && widget.thread == null) {
      WidgetsBinding.instance.addPostFrameCallback((_) async {
        await ready;
        if (!mounted ||
            _parked ||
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
    if (!_parked) controller.dispose();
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
        accountList:
            displayOf(context).touchTools && !widget.session.api.isDisplay
            ? IntelligenceAccounts(
                widget.session,
                fromChat: true,
                embedded: true,
              )
            : null,
        connect: widget.session.api.isDisplay
            ? null
            : () {
                connect = true;
              },
      );
      if (connect && mounted && model == null) {
        if (displayOf(context).touchTools) {
          await controller.refreshModels();
          return;
        }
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

  Future<void> pickBook() async {
    if (_dialog ||
        controller.busy ||
        controller.thread != null ||
        widget.origin != null) {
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
          final display = displayOf(context);
          final tv = display.couch;
          final title =
              m.thread?['title'] as String? ??
              (widget.paneHeader != null && m.mode == 'ask'
                  ? context.words.appTabChats
                  : modeName(m.mode));
          return LayoutBuilder(
            builder: (c, box) {
              final tight = box.maxHeight < 240;
              final portrait = display.mobile && !display.short;
              final phoneAsk =
                  portrait ||
                  display.panelLayout ||
                  widget.paneHeader != null &&
                      widget.origin == null &&
                      display.mobile;
              final insets = tv && widget.header
                  ? const EdgeInsets.symmetric(horizontal: 90, vertical: 40)
                  : EdgeInsets.symmetric(
                      horizontal: display.panelLayout && widget.origin == null
                          ? (display.narrow
                                ? display.inset
                                : display.wideBrowser
                                ? 48
                                : 34)
                          : phoneAsk && !tight
                          ? 20
                          : 12,
                      vertical: tight
                          ? 0
                          : phoneAsk && !display.short
                          ? 6
                          : 8,
                    );
              final unavailable = widget.thread != null && m.thread == null;
              final freeContext =
                  widget.origin == null &&
                  m.thread == null &&
                  widget.thread == null;
              final conversation =
                  widget.paneHeader != null && widget.origin == null;
              final welcome =
                  (conversation || portrait && widget.header) &&
                  freeContext &&
                  m.messages.isEmpty &&
                  !m.responding &&
                  !tight;
              final topModel =
                  !display.mobile &&
                  conversation &&
                  m.thread == null &&
                  box.maxWidth < 620 &&
                  !tv &&
                  !tight;
              final input = ChatComposer(
                m,
                key: _input,
                phoneAsk: phoneAsk,
                models: models,
                send: send,
                pick: freeContext ? pickBook : null,
                talk:
                    freeContext &&
                        m.book != null &&
                        m.includeBook &&
                        portrait &&
                        widget.session.reader.canAsk &&
                        !widget.session.offline &&
                        !widget.session.api.isDisplay
                    ? context
                          .dependOnInheritedWidgetOfExactType<VoiceScope>()
                          ?.bookAction
                          ?.call(context, widget.session, m.book!)
                    : null,
                cover: portrait && m.book != null
                    ? BookCover(widget.session, m.book!, 36)
                    : null,
                modelInHeader: topModel,
              );
              final composer = topModel
                  ? Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        ChatModel(m, models, quiet: phoneAsk),
                        Flexible(child: input),
                      ],
                    )
                  : input;
              final centered =
                  welcome &&
                  !portrait &&
                  (box.maxHeight > 505 ||
                      display.short &&
                          box.maxHeight >= 280 &&
                          box.maxWidth >= 660 &&
                          MediaQuery.textScalerOf(context).scale(17) < 22) &&
                  MediaQuery.viewInsetsOf(context).bottom == 0 &&
                  m.error == null;
              final content = Padding(
                padding: insets,
                child: Column(
                  children: [
                    if (widget.paneHeader != null && (!conversation || !tight))
                      widget.paneHeader!(title)
                    else if (widget.header && (!tight || unavailable))
                      Padding(
                        padding: EdgeInsets.symmetric(vertical: tv ? 16 : 0),
                        child: Row(
                          children: [
                            if (portrait)
                              GlassSurface(
                                child: circle(
                                  context.words.commonBack,
                                  Icons.arrow_back_ios_new,
                                  () => Navigator.maybePop(context),
                                  flat: true,
                                ),
                              )
                            else if (!tv)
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
                              child: BarTitle(
                                Padding(
                                  padding: EdgeInsets.symmetric(
                                    horizontal: portrait ? 8 : 0,
                                  ),
                                  child: text(
                                    title,
                                    tv
                                        ? 30
                                        : portrait
                                        ? 17
                                        : 16,
                                    color: portrait
                                        ? Tones.of(c).ink
                                        : tv
                                        ? white
                                        : muted,
                                    lines: 1,
                                    bold: true,
                                    align: tv
                                        ? TextAlign.left
                                        : TextAlign.center,
                                  ),
                                ),
                              ),
                            ),
                            if (!tv) SizedBox(width: portrait ? 44 : 58),
                          ],
                        ),
                      ),
                    if (portrait &&
                        !tight &&
                        (widget.header || widget.origin != null))
                      gap(8),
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
                              constraints: BoxConstraints(
                                maxWidth: tv
                                    ? 1040
                                    : display.panelLayout
                                    ? 672
                                    : 760,
                              ),
                              child: m.messages.isEmpty && !m.responding
                                  ? welcome
                                        ? ReaderWelcome(
                                            m,
                                            widget.session,
                                            pickBook,
                                            centered
                                                ? ConstrainedBox(
                                                    constraints: BoxConstraints(
                                                      maxHeight: tv ? 254 : 250,
                                                      maxWidth: tv
                                                          ? 880
                                                          : display.short ||
                                                                display
                                                                    .panelLayout
                                                          ? 620
                                                          : 680,
                                                    ),
                                                    child: composer,
                                                  )
                                                : null,
                                            suggest: !widget.header,
                                          )
                                        : portrait &&
                                              (widget.origin != null ||
                                                  m.bookContext != null)
                                        ? PhoneChatWelcome(m, widget.session)
                                        : EmptyChat(
                                            m,
                                            tv,
                                            session: widget.session,
                                            choose: freeContext
                                                ? pickBook
                                                : null,
                                          )
                                  : Transcript(m, send),
                            ),
                          ),
                        ),
                      ),
                      if (m.bookContext?['book'] case final String book
                          when !tv)
                        ReadFurther(
                          m.remote,
                          book,
                          changed: m.readingBehind,
                          key: ValueKey(book),
                        ),
                      if (m.error != null)
                        text(
                          m.error!,
                          15,
                          color: Tones.of(context).notice,
                          lines: tight ? 1 : 2,
                        ),
                      if (!portrait && (m.busy || m.responding))
                        const LinearProgressIndicator(),
                      if (!centered)
                        ConstrainedBox(
                          constraints: BoxConstraints(
                            maxWidth: tv ? 1060 : 784,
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
                          child: composer,
                        ),
                    ],
                  ],
                ),
              );
              if (conversation) {
                final showCover = m.messages.isEmpty && m.bookContext != null;
                if (display.mobile) {
                  final edge = PhoneChrome.backgroundOf(context);
                  return Stack(
                    fit: StackFit.expand,
                    clipBehavior: Clip.none,
                    children: [
                      Positioned(
                        top: -edge.top,
                        left: 0,
                        right: 0,
                        bottom: -edge.bottom,
                        child: IgnorePointer(
                          child: BookLight(
                            widget.session,
                            portrait && showCover ? m.book : null,
                            ColoredBox(
                              color: Tones.of(
                                context,
                              ).navigationCanvas.withValues(alpha: .42),
                            ),
                            navigation: true,
                            dim: .18,
                          ),
                        ),
                      ),
                      content,
                    ],
                  );
                }
                if (welcome && m.bookContext == null) return content;
                return BookLight(
                  widget.session,
                  showCover ? m.book : null,
                  content,
                  dim: .45,
                );
              }
              return content;
            },
          );
        },
      ),
    ),
  );
}
