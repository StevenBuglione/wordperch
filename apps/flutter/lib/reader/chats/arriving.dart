import 'package:flutter/widgets.dart';

import '../../domain/chat_shelf.dart';

class ChatArrival extends InheritedWidget {
  const ChatArrival({
    required this.chat,
    required this.root,
    required super.child,
    super.key,
  });
  final SavedChat? chat;
  final bool root;

  static ChatArrival? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<ChatArrival>();

  @override
  bool updateShouldNotify(ChatArrival old) =>
      old.chat?.id != chat?.id || old.root != root;
}
