import 'package:flutter/widgets.dart';

import '../../domain/chat_attachment.dart';
import '../live/session.dart';
import 'desk.dart';

typedef PickFile = Future<ChatAttachment?> Function({required bool photo});
typedef StartLive = LiveSession Function(LiveOpening opening);

class ChatExtras extends InheritedWidget {
  const ChatExtras({
    required super.child,
    this.pick,
    this.thinking,
    this.live,
    super.key,
  });
  final PickFile? pick;
  final ValueNotifier<ThinkingLevel>? thinking;
  final StartLive? live;

  static ChatExtras? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<ChatExtras>();

  @override
  bool updateShouldNotify(ChatExtras old) =>
      old.pick != pick || old.thinking != thinking || old.live != live;
}
