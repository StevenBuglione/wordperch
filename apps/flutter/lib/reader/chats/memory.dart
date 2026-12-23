import 'package:flutter/widgets.dart';

import '../../domain/chat_memory.dart';

abstract class BookSpaces extends ChangeNotifier {
  Future<BookSpace?> read(String book);
  Future<void> correct(String id, String words);
  Future<void> forget(String id);
  Future<void> forgetAll(String book);
}

class SpaceScope extends InheritedWidget {
  const SpaceScope(this.spaces, {required super.child, super.key});
  final BookSpaces spaces;

  static BookSpaces? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<SpaceScope>()?.spaces;

  @override
  bool updateShouldNotify(SpaceScope old) => old.spaces != spaces;
}
