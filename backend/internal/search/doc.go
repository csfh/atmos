// Package search finds what people look for: pages, settings, and things of this machine that have a name of their
// own, such as an app or a device. It is what the search of the sidebar shows, made without the window, so that every
// client finds the same things in the same order.
//
// The words of the pages are compared as they are typed. A slip of one letter is forgiven in a longer word, and a
// question such as "why is my fan loud" is about what it asks, not about the words that ask it.
package search
