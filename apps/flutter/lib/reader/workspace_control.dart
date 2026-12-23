import '../data/catalog.dart';
import 'listening_dock.dart';

abstract interface class WorkspaceControl {
  ListeningItem? get reading;
  void listen(CatalogBook book);
  void stopListening();
  void showChat();
}

abstract interface class Minimizable {
  void minimize();
}
