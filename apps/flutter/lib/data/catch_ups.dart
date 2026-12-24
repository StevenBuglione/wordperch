import '../domain/returning.dart';

abstract interface class CatchUps {
  Future<BookReturn> look(String book);
  Stream<BookReturn> ask(String book, String operation);
}
