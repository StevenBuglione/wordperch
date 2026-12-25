import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/conversations.dart';
import '../ask_controller.dart';
import '../components.dart';
import '../library_session.dart';
import 'talk.dart';

Future<void> openCouchTalk(
  BuildContext context,
  LibrarySession session, {
  String? thread,
  CatalogBook? book,
  String? question,
  int? chapter,
}) {
  final chat = AskController(
    Conversations(session.api, session.reader.id),
    feed: session.activity,
  );
  if (thread != null) {
    unawaited(chat.load(thread));
  } else if (book != null) {
    chat.reset(book);
    if (chapter != null) chat.reached(book.id, chapter);
  }
  return showPage<void>(
    context,
    CouchTalkPage(session, chat, question: question),
    location: thread == null
        ? ReaderLocation(['ask', ?book?.id], 'New chat')
        : ReaderLocation(['chats', thread], 'Chats'),
  );
}

class CouchTalkPage extends StatefulWidget {
  const CouchTalkPage(this.session, this.chat, {this.question, super.key});
  final LibrarySession session;
  final AskController chat;
  final String? question;

  @override
  State<CouchTalkPage> createState() => _CouchTalkPageState();
}

class _CouchTalkPageState extends State<CouchTalkPage> {
  final _talk = GlobalKey<CouchTalkState>();

  @override
  void initState() {
    super.initState();
    final ready = widget.chat.refreshModels();
    WidgetsBinding.instance.addPostFrameCallback((_) async {
      if (mounted) _talk.currentState?.entry.requestFocus();
      await ready;
      if (widget.question case final asked? when mounted) {
        _talk.currentState?.ask(asked);
      }
    });
  }

  @override
  void dispose() {
    widget.chat.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    body: SafeArea(
      child: Center(
        child: SizedBox(
          width: 1240,
          child: CouchTalk(
            widget.session,
            widget.chat,
            openChat: (id) => unawaited(widget.chat.load(id)),
            key: _talk,
          ),
        ),
      ),
    ),
  );
}
