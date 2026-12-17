"""S-wind product SDK (SaaS + inf-vein bridge). Source tree is plaintext; wheels encrypt modules.

Authority split (product API):
  - Fate owns explore → Formula / Grade / OOS / Pending
  - Voyager reverse-verifies Fate Formula and emits derivation documents only
"""

__version__ = "0.1.0rc1"

from .client import Client
from .bridge import install as install_inf_vein
from . import runner

__all__ = ["Client", "install_inf_vein", "runner", "__version__"]
