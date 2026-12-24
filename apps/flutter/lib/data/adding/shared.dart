import '../admin_door.dart';
import '../api.dart';
import '../api/calls.g.dart';
import '../api/models.g.dart' show SharedBook;

export '../api/models.g.dart' show SharedBook;

const _sharedLibrary = 'Added books';

class SharedBooks {
  SharedBooks(this.api) : _calls = ApiCalls(api), door = AdminDoor(api);
  final Api api;
  final AdminDoor door;
  final ApiCalls _calls;

  Future<SharedBook?> find(String book) async {
    try {
      return await _calls.sharedBook(id: book);
    } on ApiFailure catch (failure) {
      if (failure.status == 404) return null;
      rethrow;
    }
  }

  Future<void> remove(String book) => _calls.removeSharedBook(id: book);

  Future<bool> offered(String book, String library) async {
    try {
      final access = await door.access();
      if (access == null || !access.linked || !access.trusted) return false;
      return access.open ? await find(book) != null : library == _sharedLibrary;
    } on Object catch (_) {
      return false;
    }
  }
}
