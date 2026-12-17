"""How many AI replies each visitor, and everyone together, may have."""

import ipaddress
import math
import time
from collections.abc import Callable


def visitor(address: str) -> str:
    """Who is asking. IPv6 visitors share their /64, because one home usually has all of it."""
    try:
        ip = ipaddress.ip_address(address.split(",")[0].strip())
    except ValueError:
        return "unknown"
    if ip.version == 6:
        return str(ipaddress.ip_network(f"{ip}/64", strict=False))
    return str(ip)


class Limits:
    def __init__(self, hourly: int, daily: int, clock: Callable[[], float] = time.time):
        self.hourly, self.daily, self.clock = hourly, daily, clock
        self.windows: dict[str, tuple[float, int]] = {}
        self.day = ("", 0)

    def refuse(self, who: str) -> tuple[str, int] | None:
        """A readable refusal and seconds to wait, or None when an AI reply is allowed."""
        now = self.clock()
        start, count = self.windows.get(who, (now, 0))
        if now - start >= 3600:
            start, count = now, 0
        if count >= self.hourly:
            wait = math.ceil(start + 3600 - now)
            return f"You have used your {self.hourly} AI replies for this hour. Recipes and product names still work.", wait
        today = time.strftime("%Y-%m-%d", time.gmtime(now))
        if self.day[0] == today and self.day[1] >= self.daily:
            wait = math.ceil(86400 - now % 86400)
            return "The free AI replies for today are used up. Recipes and product names still work.", wait
        return None

    def use(self, who: str) -> None:
        now = self.clock()
        # Forget visitors whose hour has ended.
        self.windows = {v: w for v, w in self.windows.items() if now - w[0] < 3600}
        start, count = self.windows.get(who, (now, 0))
        self.windows[who] = (start, count + 1)
        today = time.strftime("%Y-%m-%d", time.gmtime(now))
        self.day = (today, (self.day[1] if self.day[0] == today else 0) + 1)
