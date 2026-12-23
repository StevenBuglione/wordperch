import 'package:flutter/widgets.dart';

import '../../data/api.dart' show Json;
import '../../domain/chat_attachment.dart';
import '../voice/conversation.dart';
import 'desk.dart';

typedef PickFile = Future<ChatAttachment?> Function({required bool photo});
typedef SaveTalk =
    Future<String?> Function({
      required String? thread,
      required String? book,
      required List<VoiceLine> lines,
      List<Json> moments,
    });

class ChatExtras extends InheritedWidget {
  const ChatExtras({
    required super.child,
    this.pick,
    this.thinking,
    this.saveTalk,
    super.key,
  });
  final PickFile? pick;
  final ValueNotifier<ThinkingLevel>? thinking;
  final SaveTalk? saveTalk;

  static ChatExtras? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<ChatExtras>();

  @override
  bool updateShouldNotify(ChatExtras old) =>
      old.pick != pick || old.thinking != thinking || old.saveTalk != saveTalk;
}
