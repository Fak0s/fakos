---
sidebar_position: 10
---

# Resources

`9` is a split panel of every listable API in the cluster. Custom resources are marked `crd` and listed first. Built-in kinds are marked `api`.

The left pane is the kind. The right pane is the objects of that kind, following the namespace on screen for namespaced kinds and showing cluster objects in every namespace.

| Key | Action |
| --- | --- |
| `tab` | Move between the kind list and the object list |
| Enter | On a kind, jump to its objects. On an object, open YAML |
| `Y` | Open the selected object in `$EDITOR` |
| `C` | Keep only custom resources |
| `/` | Filter the current list |

A kind you cannot list stays empty after one notice. Fakos watches only the selected kind, and only while this tab is open.
