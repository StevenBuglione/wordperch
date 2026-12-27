import '../catalog.dart';

abstract interface class KeptItem {
  String get id;
  CatalogBook get book;
  int get bytes;
  int get date;
  bool get automatic;
  bool get waiting;
}
