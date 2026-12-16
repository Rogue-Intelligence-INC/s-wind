"""S-wind product SDK (SaaS + inf-vein bridge). Source tree is plaintext; wheels encrypt modules."""

__version__ = "0.1.0rc1"

from .client import Client
from .bridge import install as install_inf_vein

__all__ = ["Client", "install_inf_vein", "__version__"]
